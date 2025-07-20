use crate::{
    Game,
    game::{self, map::Map},
};
use game::player::{Direction, Player};
use std::{
    collections::HashSet,
    net::{SocketAddr, UdpSocket},
};

pub const MAX_PLAYERS: usize = 20;

pub fn handle_message(socket: &UdpSocket, game: &mut Game, src: &SocketAddr, msg: &str) {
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
            broadcast_except(socket, game, spawn.as_str(), *src);
            // broadcast_update_except(socket, game, *src);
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
                        let update = format!(
                            "Update:{},{},{},{},{}",
                            p.name,
                            p.x,
                            p.y,
                            p.direction.to_angle(),
                            p.health
                        );
                        broadcast_except(socket, game, update.as_str(), *src);

                        // broadcast_update_except(socket, game, *src);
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
                // broadcast_update_except(socket, game, *src);
                let update = format!(
                    "Update:{},{},{},{},{}",
                    p.name,
                    p.x,
                    p.y,
                    p.direction.to_angle(),
                    p.health
                );
                broadcast_except(socket, game, update.as_str(), *src);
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
                    if player_addr == src {
                        // Shooter cannot hit themselves
                        continue;
                    }

                    if let Some(target) = game.players.get(player_addr) {
                        let dx = target.x as isize - shooter_x as isize;
                        let dy = target.y as isize - shooter_y as isize;

                        let hit = match shooter_dir {
                            Direction::Up => dx < 1 && dy < 0 && dy >= -30,
                            Direction::Down => dx < 1 && dy > 0 && dy <= 30,
                            Direction::Left => dy < 1 && dx < 0 && dx >= -30,
                            Direction::Right => dy < 1 && dx > 0 && dx <= 30, // corrected dx <= 5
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
                                if let Err(e) =
                                    socket.send_to(eliminated_msg.as_bytes(), client_addr)
                                {
                                    eprintln!(
                                        "❌ Error sending 'Eliminated' message to {}: {}",
                                        client_addr, e
                                    );
                                }
                            }
                        } else {
                            // Player hit but not killed, send "YouWereHit" to the target
                            let hit_notification_to_target = format!("YouWereHit:{}", shooter_name);
                            if let Err(e) = socket
                                .send_to(hit_notification_to_target.as_bytes(), &addr_to_damage)
                            {
                                eprintln!(
                                    "❌ Error sending 'YouWereHit' message to {}: {}",
                                    addr_to_damage, e
                                );
                            }
                        }
                    }
                }
            }

            // Final pass: Update killer's score and remove the player (separate mutable borrows)
            if killer_gains_kill {
                if let Some(s) = game.players.get_mut(src) {
                    // Now it's safe to mutably borrow `src`
                    s.add_kill();
                    println!(
                        "➕ Player '{}' gained a kill. Total kills: {}",
                        s.name, s.kills
                    );
                    let kill_confirm_msg = format!(
                        "YouKilled:{}",
                        killed_player_name.unwrap_or_else(|| "Unknown".to_string())
                    );
                    if let Err(e) = socket.send_to(kill_confirm_msg.as_bytes(), src) {
                        eprintln!(
                            "❌ Error sending 'YouKilled' message to killer {}: {}",
                            src, e
                        );
                    }
                }
            }

            // Perform actual server-side removal (final mutable borrow)
            if let Some(eliminated_addr) = killed_player_addr {
                game.remove_player(&eliminated_addr);
                // Check if the killer is now the only player left in the game
                if game.players.len() == 1 {
                    if let Some((addr, player)) = game.players.iter().next() {
                        println!(
                            "🏆 Player '{}' is the last one standing! Sending 'YouWin'.",
                            player.name
                        );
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

pub fn broadcast_except(socket: &UdpSocket, game: &Game, message: &str, exclude: SocketAddr) {
    for addr in game.players.keys() {
        if *addr != exclude {
            if let Err(e) = socket.send_to(message.as_bytes(), addr) {
                eprintln!("❌ Error sending message to {}: {}", addr, e);
            }
        }
    }
}
