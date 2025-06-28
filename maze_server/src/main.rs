use std::net::{UdpSocket, SocketAddr};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

mod map;
use map::Map;
use rand::Rng;

#[derive(Debug)]
struct Player {
    name: String,
    x: f32,
    y: f32,
    direction: f32,
    last_seen: Instant,
}

#[derive(Debug)]
struct Game {
    players: HashMap<SocketAddr, Player>,
    map: Option<Map>,
}

fn find_spawn(map: &Map) -> (f32, f32) {
    let mut rng = rand::thread_rng();
    loop {
        let x = rng.gen_range(1..map.width - 1);
        let y = rng.gen_range(1..map.height - 1);
        if map.grid[y][x] == ' ' {
            return (x as f32, y as f32);
        }
    }
}

fn main() -> std::io::Result<()> {
    let socket = UdpSocket::bind("0.0.0.0:34254")?;
    socket.set_nonblocking(true)?;
    println!("Server listening on 0.0.0.0:34254");

    let game = Arc::new(Mutex::new(Game {
        players: HashMap::new(),
        map: None,
    }));

    let socket_recv = socket.try_clone()?;
    let game_recv = Arc::clone(&game);

    // === Receive Messages Thread ===
    thread::spawn(move || {
        let mut buf = [0u8; 1024];

        loop {
            if let Ok((amt, src)) = socket_recv.recv_from(&mut buf) {
                if let Ok(msg) = std::str::from_utf8(&buf[..amt]) {
                    let msg = msg.trim();
                    let mut game = game_recv.lock().unwrap();

                    if let Some(player) = game.players.get_mut(&src) {
                        player.last_seen = Instant::now();
                    }

                    if msg.starts_with("Join:") {
                        let name = msg.trim_start_matches("Join:").to_string();
                        println!("{} joined as {}", src, name);

                        if game.map.is_none() {
                            println!("Generating maze...");
                            game.map = Some(Map::generate());
                        }

                        let (x, y) = find_spawn(game.map.as_ref().unwrap());

                        game.players.insert(src, Player {
                            name: name.clone(),
                            x,
                            y,
                            direction: 0.0,
                            last_seen: Instant::now(),
                        });

                        let reply = format!("Welcome:{}", name);
                        let _ = socket_recv.send_to(reply.as_bytes(), src);

                        if let Some(map) = &game.map {
                            let mut lines = vec![format!("Maze:{},{}", map.width, map.height)];
                            for row in &map.grid {
                                lines.push(row.iter().collect());
                            }
                            let maze_text = lines.join("|");
                            let _ = socket_recv.send_to(maze_text.as_bytes(), src);
                        }
                    } else if msg.starts_with("Move:") {
                        // 💡 Fix: clone map info BEFORE mutable borrow
                        let map_info = game.map.as_ref().map(|map| {
                            (map.width, map.height, map.grid.clone())
                        });

                        if let Some(player) = game.players.get_mut(&src) {
                            let (dx, dy) = match msg.trim_start_matches("Move:") {
                                "UP" => (0.0, -1.0),
                                "DOWN" => (0.0, 1.0),
                                "LEFT" => (-1.0, 0.0),
                                "RIGHT" => (1.0, 0.0),
                                _ => (0.0, 0.0),
                            };

                            if let Some((width, height, grid)) = map_info {
                                let new_x = player.x + dx;
                                let new_y = player.y + dy;
                                let cx = new_x.round() as usize;
                                let cy = new_y.round() as usize;

                                if cy < height && cx < width && grid[cy][cx] == ' ' {
                                    player.x = new_x;
                                    player.y = new_y;
                                    println!("{} moved to ({}, {})", player.name, new_x, new_y);
                                }
                            }
                        }
                    } else if msg.starts_with("Rotate:") {
                        if let Some(player) = game.players.get_mut(&src) {
                            match msg.trim_start_matches("Rotate:") {
                                "LEFT" => {
                                    player.direction = (player.direction - 90.0).rem_euclid(360.0);
                                }
                                "RIGHT" => {
                                    player.direction = (player.direction + 90.0).rem_euclid(360.0);
                                }
                                _ => {}
                            }
                            println!("{} rotated to {}°", player.name, player.direction);
                        }
                    } else if msg == "Shoot" {
                        if let Some(shooter) = game.players.get(&src) {
                            let (sx, sy, dir) = (shooter.x, shooter.y, shooter.direction);
                            for (addr, target) in game.players.iter() {
                                if addr == &src {
                                    continue;
                                }
                                let dx = target.x - sx;
                                let dy = target.y - sy;
                                let hit = match dir as i32 {
                                    0 => dx.abs() < 0.1 && dy < 0.0 && dy > -5.0,
                                    90 => dy.abs() < 0.1 && dx > 0.0 && dx < 5.0,
                                    180 => dx.abs() < 0.1 && dy > 0.0 && dy < 5.0,
                                    270 => dy.abs() < 0.1 && dx < 0.0 && dx > -5.0,
                                    _ => false,
                                };

                                if hit {
                                    println!("{} hit {}", shooter.name, target.name);
                                    let msg = format!("Hit:{}", target.name);
                                    for addr in game.players.keys() {
                                        let _ = socket_recv.send_to(msg.as_bytes(), addr);
                                    }
                                    break;
                                }
                            }
                        }
                    }
                }
            }

            thread::sleep(Duration::from_millis(10));
        }
    });

    // === Broadcast State & Cleanup Loop ===
    loop {
        let mut game = game.lock().unwrap();

        // Cleanup stale players
        let now = Instant::now();
        game.players.retain(|_addr, player| {
            if now.duration_since(player.last_seen) > Duration::from_secs(60) {
                println!("Disconnected: {}", player.name);
                false
            } else {
                true
            }
        });

        // Broadcast game state
        let mut update_msg = String::from("Update:");
        for player in game.players.values() {
            let entry = format!("{},{},{},{}|", player.name, player.x, player.y, player.direction);
            update_msg.push_str(&entry);
        }
        update_msg.pop(); // Remove trailing |

        for addr in game.players.keys() {
            let _ = socket.send_to(update_msg.as_bytes(), addr);
        }

        drop(game);
        thread::sleep(Duration::from_millis(50));
    }
}
