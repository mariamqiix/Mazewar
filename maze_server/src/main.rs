use std::collections::{HashMap, HashSet};
use std::io::ErrorKind;
use std::net::{SocketAddr, UdpSocket};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

mod game;
use game::map::Map;
use game::player::{Direction, Player};

const MAX_PLAYERS: usize = 20;
const TICK_RATE: Duration = Duration::from_millis(16);
const SERVER_ADDRESS: &str = "0.0.0.0:34254"; // Use a constant for the server address

#[derive(Debug, Clone)]
struct Game {
    players: HashMap<SocketAddr, Player>,
    map: Option<Map>,
    difficulty: Option<u8>,
}

impl Game {
    // Resets the game state
    fn reset(&mut self) {
        println!("🔄 All players left. Resetting game state.");
        self.players.clear();
        self.map = None;
        self.difficulty = None;
    }
    fn remove_player(&mut self, addr: &SocketAddr) {
        if let Some(player) = self.players.remove(addr) {
            println!("➖ Player '{}' ({}) removed from game.", player.name, addr);
        } else {
            println!("⚠️ Attempted to remove non-existent player at {}", addr);
        }
    }
}

fn main() -> std::io::Result<()> {
    let socket = match UdpSocket::bind(SERVER_ADDRESS) {
        Ok(s) => {
            println!("✅ Server listening on {}", SERVER_ADDRESS);
            s
        }
        Err(e) => {
            eprintln!("❌ Error binding to {}: {}", SERVER_ADDRESS, e);
            // Provide specific guidance for common errors
            if e.kind() == ErrorKind::AddrInUse {
                eprintln!(
                    "💡 The address is already in use. Another instance of the server might be running, or another application is using port 34254."
                );
                eprintln!("   Please close the conflicting application or try a different port.");
            } else if e.kind() == ErrorKind::PermissionDenied {
                eprintln!(
                    "💡 Permission denied. You might need elevated privileges (e.g., run as administrator/root) to bind to this address/port."
                );
            }
            return Err(e); // Propagate the error to exit the program
        }
    };
    socket.set_nonblocking(true)?;

    let game = Arc::new(Mutex::new(Game {
        players: HashMap::new(),
        map: None,
        difficulty: None,
    }));

    let socket_recv = socket.try_clone()?;
    let game_recv = Arc::clone(&game);

    thread::spawn(move || {
        let mut buf = [0u8; 1024];
        loop {
            // Use recv_from in a loop to process all available messages
            // before sleeping. This is good for bursty traffic.
            match socket_recv.recv_from(&mut buf) {
                Ok((amt, src)) => {
                    if let Ok(msg) = std::str::from_utf8(&buf[..amt]) {
                        let msg = msg.trim().to_string();
                        let mut game = game_recv.lock().unwrap(); // Lock the game state
                        handle_message(&socket_recv, &mut game, &src, &msg);
                    } else {
                        eprintln!("⚠️ Received non-UTF8 message from {}", src);
                    }
                }
                Err(ref e) if e.kind() == ErrorKind::WouldBlock => {
                    // No data available, sleep for a bit to prevent busy-waiting
                    thread::sleep(Duration::from_micros(500));
                }
                Err(e) => {
                    // Other errors during receive (e.g., connection reset by peer)
                    eprintln!("❌ Error receiving from socket: {}", e);
                    // This error might indicate a client disconnected forcefully
                    // For UDP, we typically rely on client-sent "Exit" or timeouts
                    // However, you could check for specific error kinds related to closed connections
                    // and try to remove the client if possible, but UDP usually doesn't give this info.
                }
            }
        }
    });

    // Game loop that can also handle potential inactivity cleanup (if implemented later)
    loop {
        // Here you would typically process game logic,
        // send periodic updates, and potentially check for player inactivity.
        // For now, it just sleeps to keep the main thread alive.
        thread::sleep(TICK_RATE);

        // Example of a minimal game loop action:
        let mut game = game.lock().unwrap();
        // You could add periodic broadcasts here, or update game state
        // based on queued inputs from the receive thread.
        // For this example, we'll keep it simple as the handle_message
        // already broadcasts on specific events.

        // Check for game reset condition
        if game.players.is_empty() && game.map.is_some() {
            // Only reset if a map was generated
            game.reset();
        } 
        // else if game.players.len() == 1 {
        //     // One player remaining, declare winner (assuming a last-man-standing game)
        //     if let Some((_, winner_player)) = game.players.iter().next() {
        //         if winner_player.kills > 0 {
        //             // println!(
        //             //     "🏆 Player '{}' is the winner! Game will reset soon.",
        //             //     winner_player.name
        //             // );
        //         }
        //         // You might want to send a specific "Win" message to the client here
        //         // For simplicity, we'll just log and let the game reset when they leave.
        //     }
        // }
    }
}

fn broadcast_update_except(socket: &UdpSocket, game: &Game, exclude: SocketAddr) {
    let update = format!(
        "Update:{}",
        game.players
            .values()
            .map(|p| {
                format!(
                    "{},{},{},{},{},{},{}",
                    p.name.trim(),
                    p.x,
                    p.y,
                    p.direction.to_angle(),
                    p.health,
                    p.score,
                    p.kills
                )
            })
            .collect::<Vec<_>>()
            .join(":")
    );

    for addr in game.players.keys() {
        if *addr != exclude {
            // Log errors if sending fails for a specific client
            if let Err(e) = socket.send_to(update.as_bytes(), addr) {
                eprintln!("❌ Error sending update to {}: {}", addr, e);
            }
        }
    }
}

fn handle_message(socket: &UdpSocket, game: &mut Game, src: &SocketAddr, msg: &str) {
    match msg {
        m if m.starts_with("Join:") => {
            let parts: Vec<&str> = m.trim_start_matches("Join:").split(':').collect();
            let name = parts.get(0).unwrap_or(&"").to_string(); // Default to empty string for name validation
            let requested_difficulty_str = parts.get(1).unwrap_or(&"1");
            let requested_difficulty = requested_difficulty_str.parse().unwrap_or(1);

            // 1. Validate username uniqueness
            if name.is_empty() || game.players.values().any(|p| p.name == name) {
                let error_msg = if name.is_empty() {
                    "Error:UsernameEmpty".to_string()
                } else {
                    format!("Error:UsernameTaken:{}", name)
                };
                println!("🚫 {}: {} - Sending error message.", src, error_msg);
                if let Err(e) = socket.send_to(error_msg.as_bytes(), src) {
                    eprintln!("❌ Error sending username error to {}: {}", src, e);
                }
                return; // Do not process join further
            }

            if game.players.len() >= MAX_PLAYERS {
                println!("🚫 Server full. Denying join request from {}.", src);
                if let Err(e) = socket.send_to(b"ServerFull", src) {
                    eprintln!("❌ Error sending 'ServerFull' to {}: {}", src, e);
                }
                return;
            }

            // If a player is re-joining with the same IP but a new name (or after disconnect),
            // ensure old entry is removed. This might be needed if the client disconnects without "Exit".
            // A more robust solution would involve inactivity timeouts.
            game.players.remove(src);

            // Determine map generation:
            // If no map exists, this is the first player. Use their requested difficulty.
            // If a map already exists, use its established difficulty for all new players.
            let current_difficulty_to_use = if game.map.is_none() {
                // First player joining, use their requested difficulty
                // Ensure difficulty is within a valid range (e.g., 1 to 3)
                let actual_difficulty = requested_difficulty.clamp(1, 3);
                game.map = Some(Map::generate(actual_difficulty));
                game.difficulty = Some(actual_difficulty);
                println!(
                    "🗺️ New map generated with difficulty: {} (requested: {})",
                    actual_difficulty, requested_difficulty
                );
                actual_difficulty
            } else {
                // Map already exists, use the existing difficulty for new players
                game.difficulty.unwrap_or(1) // Should always be Some if map is Some
            };

            let map = game.map.as_ref().unwrap(); // map is guaranteed to be Some now
            let taken: HashSet<(usize, usize)> =
                game.players.values().map(|p| (p.x, p.y)).collect();
            let player = Player::new(&name, &src.to_string(), map, &taken);

            let mut maze_data = format!("Maze:{},{}", map.width, map.height);
            for row in &map.grid {
                maze_data.push('|');
                maze_data.push_str(&row.iter().collect::<String>());
            }

            let spawn = format!(
                "Spawn:{},{},{},{},100", // Initial health 100
                player.name,
                player.x,
                player.y,
                player.direction.to_angle()
            );

            game.players.insert(*src, player.clone());
            println!(
                "➕ Player '{}' ({}) joined the game. Map difficulty: {}",
                name, src, current_difficulty_to_use
            );

            // Send welcome messages
            if let Err(e) = socket.send_to(format!("Welcome:{}", name).as_bytes(), src) {
                eprintln!("❌ Error sending 'Welcome' to {}: {}", src, e);
            }
            if let Err(e) = socket.send_to(maze_data.as_bytes(), src) {
                eprintln!("❌ Error sending 'Maze' data to {}: {}", src, e);
            }
            if let Err(e) = socket.send_to(spawn.as_bytes(), src) {
                eprintln!("❌ Error sending 'Spawn' data to {}: {}", src, e);
            }

            // Broadcast new player to others

            broadcast_update_except(socket, game, *src);
            // Also, send an update to the new player with everyone else's state
            // (the broadcast_update_except doesn't send to the new player)
            // A full update might be necessary for the new player to see existing players
            let full_update = format!(
                "Update:{}",
                game.players
                    .values()
                    .map(|p| {
                        format!(
                            "{},{},{},{},{},{},{}",
                            p.name.trim(),
                            p.x,
                            p.y,
                            p.direction.to_angle(),
                            p.health,
                            p.score,
                            p.kills
                        )
                    })
                    .collect::<Vec<_>>()
                    .join("|")
            );
            if let Err(e) = socket.send_to(full_update.as_bytes(), src) {
                eprintln!(
                    "❌ Error sending initial full update to new player {}: {}",
                    src, e
                );
            }
        }
        m if m.starts_with("Move:") => {
            let parts: Vec<&str> = m.trim_start_matches("Move:").split(':').collect();
            if parts.len() == 4 {
                let dir_str = parts[0];
                let x = parts[1].parse::<f32>().unwrap_or(-1.0);
                let y = parts[2].parse::<f32>().unwrap_or(-1.0);
                let _rotation = parts[3].parse::<f32>().unwrap_or(0.0); // Rotation is received but not used by player.move_player directly

                let dir = match dir_str {
                    "UP" => Some(Direction::Up),
                    "DOWN" => Some(Direction::Down),
                    "LEFT" => Some(Direction::Left),
                    "RIGHT" => Some(Direction::Right),
                    _ => None,
                };

                if let Some(dir) = dir {
                    if let Some(p) = game.players.get_mut(&src) {
                        // Crucially, you should validate this movement against the map on the server side
                        // For now, it trusts client-sent X, Y, which is a security risk.
                        // Ideally: p.move_player(dir, &game.map.as_ref().unwrap());
                        // And then update p.x, p.y based on the result.
                        p.move_player(x, y, dir); // This currently sets player's x,y directly.
                        broadcast_update_except(socket, game, *src);
                    }
                } else {
                    println!("⚠️ Invalid move direction from {}: {}", src, m);
                }
            } else {
                println!("⚠️ Malformed move message from {}: {}", src, m);
            }
        }
        m if m.starts_with("Rotate:") => {
            if let Some(p) = game.players.get_mut(src) {
                match m.trim_start_matches("Rotate:") {
                    "LEFT" => p.direction = p.direction.rotate_left(),
                    "RIGHT" => p.direction = p.direction.rotate_right(),
                    _ => {}
                }
                broadcast_update_except(socket, game, *src);
            }
        }
m if m.starts_with("Shoot:") => {
            let shooter_name = game.players.get(src).map(|p| p.name.clone());
            let shooter_pos = game.players.get(src).map(|p| (p.x, p.y, p.direction));

            let mut killed_player_name: Option<String> = None;
            let mut killed_player_addr: Option<SocketAddr> = None;
            let mut killer_gains_kill: bool = false; // Flag to indicate if killer should gain a kill

            // Get a list of all current player addresses before any potential modifications
            let all_player_addrs: Vec<_> = game.players.keys().cloned().collect();

            if let (Some(shooter_name), Some((shooter_x, shooter_y, shooter_dir))) =
                (shooter_name, shooter_pos)
            {
                // Inform all clients that a shot was fired (for visual effects on client side)
                for addr in &all_player_addrs {
                    if let Err(e) = socket.send_to(msg.as_bytes(), addr) {
                        eprintln!("❌ Error sending 'Shoot' message to {}: {}", addr, e);
                    }
                }

                // Temporary list to hold addresses of players who were hit and need damage/status updates
                let mut players_to_process: Vec<SocketAddr> = Vec::new();

                // First pass: Identify who was hit (immutable borrow)
                for player_addr in &all_player_addrs {
                    if player_addr == src { // Shooter cannot hit themselves
                        continue;
                    }

                    if let Some(target) = game.players.get(player_addr) {
                        let dx = target.x as isize - shooter_x as isize;
                        let dy = target.y as isize - shooter_y as isize;

                        let hit = match shooter_dir {
                            Direction::Up => dx == 0 && dy < 0 && dy >= -5,
                            Direction::Down => dx == 0 && dy > 0 && dy <= 5,
                            Direction::Left => dy == 0 && dx < 0 && dx >= -5,
                            Direction::Right => dy == 0 && dx > 0 && dy <= 5,
                        };

                        if hit {
                            players_to_process.push(*player_addr);
                            break; // Only one hit per shot
                        }
                    }
                }

                // Second pass: Apply damage and check for elimination (mutable borrow on targets)
                // This loop will usually run at most once due to the 'break' in the first pass
                for addr_to_damage in players_to_process {
                    if let Some(target) = game.players.get_mut(&addr_to_damage) {
                        println!("🎯 Player '{}' hit '{}'!", shooter_name, target.name);
                        target.take_damage(50); // Apply damage

                        if target.health == 0 {
                            println!(
                                "💀 Player '{}' was eliminated by '{}'.",
                                target.name, shooter_name
                            );
                            killed_player_name = Some(target.name.clone());
                            killed_player_addr = Some(addr_to_damage);
                            killer_gains_kill = true; // Mark that killer needs a score update

                            // Broadcast elimination message to ALL clients
                            let eliminated_msg = format!("Eliminated:{}", target.name);
                            for client_addr in &all_player_addrs {
                                if let Err(e) = socket.send_to(eliminated_msg.as_bytes(), client_addr) {
                                    eprintln!("❌ Error sending 'Eliminated' message to {}: {}", client_addr, e);
                                }
                            }
                        } else {
                            // Player hit but not killed, send "YouWereHit" to the target
                            let hit_notification_to_target = format!("YouWereHit:{}", shooter_name);
                            if let Err(e) = socket.send_to(hit_notification_to_target.as_bytes(), &addr_to_damage) {
                                eprintln!("❌ Error sending 'YouWereHit' message to {}: {}", addr_to_damage, e);
                            }
                        }
                    }
                }
            }

            // Final pass: Update killer's score and remove the player (separate mutable borrows)
            if killer_gains_kill {
                if let Some(s) = game.players.get_mut(src) { // Now it's safe to mutably borrow `src`
                    s.add_kill();
                    println!(
                        "➕ Player '{}' gained a kill. Total kills: {}",
                        s.name, s.kills
                    );
                    let kill_confirm_msg = format!("YouKilled:{}", killed_player_name.unwrap_or_else(|| "Unknown".to_string()));
                    if let Err(e) = socket.send_to(kill_confirm_msg.as_bytes(), src) {
                        eprintln!("❌ Error sending 'YouKilled' message to killer {}: {}", src, e);
                    }
                }
            }

            // Perform actual server-side removal (final mutable borrow)
            if let Some(eliminated_addr) = killed_player_addr {
                game.remove_player(&eliminated_addr);
                // Check if the killer is now the only player left in the game
                if game.players.len() == 1 {
                    if let Some((addr, player)) = game.players.iter().next() {
                        println!("🏆 Player '{}' is the last one standing! Sending 'YouWin'.", player.name);
                        if let Err(e) = socket.send_to(b"YouWin", addr) {
                            eprintln!("❌ Error sending 'YouWin' to {}: {}", addr, e);
                        }
                    }
                }
            }
        }
        "Exit" => {
            if let Some(player) = game.players.remove(src) {
                println!("➖ Player '{}' ({}) left the game.", player.name, src);
                // Send broadcast message to all remaining players
                let leave_msg = format!("Leave:{}", player.name);
                for (addr, _) in &game.players {
                    if let Err(e) = socket.send_to(leave_msg.as_bytes(), addr) {
                        eprintln!("❌ Error sending 'Leave' message to {}: {}", addr, e);
                    }
                }
                broadcast_update_except(socket, game, *src); // Send a full update to reflect player count change
            }
        }
        "IsMapGenerated" => {
            let map_status = if game.map.is_some() {
                "MapStatus:true"
            } else {
                "MapStatus:false"
            };
            println!(
                "❓ Client {} queried map status. Responding: {}",
                src, map_status
            );
            if let Err(e) = socket.send_to(map_status.as_bytes(), src) {
                eprintln!("❌ Error sending map status to {}: {}", src, e);
            }
        }
        _ => {
            println!("❓ Unrecognized message from {}: {}", src, msg);
        }
    }
}