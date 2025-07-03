use std::collections::{HashMap, HashSet};
use std::net::{SocketAddr, UdpSocket};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

mod game;
use game::map::Map;
use game::player::{Direction, Player};

const MAX_PLAYERS: usize = 20;
const TICK_RATE: Duration = Duration::from_millis(16);

#[derive(Debug, Clone)]
struct Game {
    players: HashMap<SocketAddr, Player>,
    map: Option<Map>,
    difficulty: Option<u8>,
}

fn main() -> std::io::Result<()> {
    let socket = UdpSocket::bind("0.0.0.0:34254")?;
    socket.set_nonblocking(true)?;
    println!("✅ Server listening on 0.0.0.0:34254");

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
            while let Ok((amt, src)) = socket_recv.recv_from(&mut buf) {
                if let Ok(msg) = std::str::from_utf8(&buf[..amt]) {
                    println!("[Received] {}: {}", src, msg); // Debug print
                    let msg = msg.trim().to_string();
                    let mut game = game_recv.lock().unwrap();
                    handle_message(&socket_recv, &mut game, &src, &msg);
                }
            }
            thread::sleep(Duration::from_micros(500));
        }
    });

    // Game loop without inactivity cleanup
    loop {
        thread::sleep(TICK_RATE);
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
            let _ = socket.send_to(update.as_bytes(), addr);
        }
    }
}

// fn broadcast_update_except(socket: &UdpSocket, game: &Game, exclude: SocketAddr) {
//     for (addr, _) in &game.players {
//         if *addr == exclude {
//             continue;
//         }

//         // Format player update string, excluding this specific addr
//         let update = format!(
//             "Update:{}",
//             game.players
//                 .iter()
//                 .filter(|(other_addr, _)| *other_addr != addr) // exclude this player
//                 .map(|(_, p)| {
//                     format!(
//                         "{},{},{},{},{},{},{}",
//                         p.name.trim(),
//                         p.x,
//                         p.y,
//                         p.direction.to_angle(),
//                         p.health,
//                         p.score,
//                         p.kills
//                     )
//                 })
//                 .collect::<Vec<_>>()
//                 .join(":")
//         );

//         let _ = socket.send_to(update.as_bytes(), addr);
//     }
// }

fn handle_message(socket: &UdpSocket, game: &mut Game, src: &SocketAddr, msg: &str) {
    match msg {
        m if m.starts_with("Join:") => {
            let parts: Vec<&str> = m.trim_start_matches("Join:").split(':').collect();
            let name = parts.get(0).unwrap_or(&"Player").to_string();
            let difficulty = parts.get(1).unwrap_or(&"1").parse().unwrap_or(1);

            if game.players.len() >= MAX_PLAYERS {
                let _ = socket.send_to(b"ServerFull", src);
                return;
            }

            if game.map.is_none() {
                game.map = Some(Map::generate(difficulty));
                game.difficulty = Some(difficulty);
            }

            let map = game.map.as_ref().unwrap();
            let taken: HashSet<(usize, usize)> =
                game.players.values().map(|p| (p.x, p.y)).collect();
            let player = Player::new(&name, &src.to_string(), map, &taken);

            let mut maze_data = format!("Maze:{},{}", map.width, map.height);
            for row in &map.grid {
                maze_data.push('|');
                maze_data.push_str(&row.iter().collect::<String>());
            }

            let spawn = format!(
                "Spawn:{},{},{},{},100",
                player.name,
                player.x,
                player.y,
                player.direction.to_angle()
            );

            game.players.insert(*src, player.clone());

            let _ = socket.send_to(format!("Welcome:{}", name).as_bytes(), src);
            let _ = socket.send_to(maze_data.as_bytes(), src);
            let _ = socket.send_to(spawn.as_bytes(), src);

            broadcast_update_except(socket, game, *src);
        }
        // m if m.starts_with("Move:") => {
        //     if let Some(dir) = match m.trim_start_matches("Move:") {
        //         "UP" => Some(Direction::Up),
        //         "DOWN" => Some(Direction::Down),
        //         "LEFT" => Some(Direction::Left),
        //         "RIGHT" => Some(Direction::Right),
        //         _ => None,
        //     } {
        //         if let Some(map) = game.map.as_ref().cloned() {
        //             if let Some(p) = game.players.get_mut(src) {
        //                 p.move_player(dir, &map);
        //                 broadcast_update_except(socket, game, *src);
        //             }
        //         }
        //     }
        // }
        m if m.starts_with("Move:") => {
            let parts: Vec<&str> = m.trim_start_matches("Move:").split(':').collect();

            if parts.len() == 4 {
                let dir_str = parts[0];
                let x = parts[1].parse::<f32>().unwrap_or(-1.0);
                let y = parts[2].parse::<f32>().unwrap_or(-1.0);
                let rotation = parts[3].parse::<f32>().unwrap_or(0.0);

                let dir = match dir_str {
                    "UP" => Some(Direction::Up),
                    "DOWN" => Some(Direction::Down),
                    "LEFT" => Some(Direction::Left),
                    "RIGHT" => Some(Direction::Right),
                    _ => None,
                };

                if let Some(dir) = dir {
                    if let Some(p) = game.players.get_mut(&src) {
                        p.move_player(x, y, dir);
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
        "Shoot" => {
            let shooter = game.players.get(src).cloned();
            let keys: Vec<_> = game.players.keys().cloned().collect();

            if let Some(shooter) = shooter {
                for addr in keys {
                    if addr == *src {
                        continue;
                    }

                    let hit = if let Some(target) = game.players.get(&addr) {
                        let dx = target.x as isize - shooter.x as isize;
                        let dy = target.y as isize - shooter.y as isize;
                        match shooter.direction {
                            Direction::Up => dx == 0 && dy < 0 && dy >= -5,
                            Direction::Down => dx == 0 && dy > 0 && dy <= 5,
                            Direction::Left => dy == 0 && dx < 0 && dx >= -5,
                            Direction::Right => dy == 0 && dx > 0 && dx <= 5,
                        }
                    } else {
                        false
                    };

                    if hit {
                        if let Some(target) = game.players.get_mut(&addr) {
                            target.take_damage(100);
                            if target.health == 0 {
                                target.respawn(shooter.x, shooter.y);
                            }
                            let msg = format!("Hit:{}", target.name);
                            let _ = socket.send_to(msg.as_bytes(), &addr);
                        }
                        if let Some(s) = game.players.get_mut(src) {
                            s.add_kill();
                        }
                        broadcast_update_except(socket, game, *src);
                        break;
                    }
                }
            }
        }
        "Exit" => {
            game.players.remove(src);
            broadcast_update_except(socket, game, *src);
        }
        _ => {}
    }
}
