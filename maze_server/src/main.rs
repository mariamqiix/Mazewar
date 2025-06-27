use std::net::UdpSocket;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

#[derive(Debug)]
struct Player {
    name: String,
    x: f32,
    y: f32,
    direction: f32, // 0=up, 90=right, 180=down, 270=left
}

fn main() -> std::io::Result<()> {
    let socket = UdpSocket::bind("0.0.0.0:34254")?;
    socket.set_nonblocking(true)?;
    println!("Server listening on 0.0.0.0:34254");

    let players = Arc::new(Mutex::new(HashMap::<std::net::SocketAddr, Player>::new()));
    let socket_recv = socket.try_clone()?;
    let players_recv = Arc::clone(&players);

    // Thread: Receive messages
    thread::spawn(move || {
        let mut buf = [0u8; 1024];

        loop {
            if let Ok((amt, src)) = socket_recv.recv_from(&mut buf) {
                if let Ok(msg) = std::str::from_utf8(&buf[..amt]) {
                    let msg = msg.trim();
                    if msg.starts_with("Join:") {
                        let name = msg.trim_start_matches("Join:").to_string();
                        println!("{} joined as {}", src, name);

                        let mut players = players_recv.lock().unwrap();
                        players.insert(src, Player {
                            name: name.clone(),
                            x: 0.0,
                            y: 0.0,
                            direction: 0.0,
                        });

                        let reply = format!("Welcome:{}", name);
                        socket_recv.send_to(reply.as_bytes(), src).unwrap();
                    } else if msg.starts_with("Move:") {
                        let direction = msg.trim_start_matches("Move:");
                        let mut players = players_recv.lock().unwrap();

                        if let Some(player) = players.get_mut(&src) {
                            match direction {
                                "UP" => player.y -= 1.0,
                                "DOWN" => player.y += 1.0,
                                "LEFT" => player.x -= 1.0,
                                "RIGHT" => player.x += 1.0,
                                _ => println!("Unknown direction: {}", direction),
                            }
                            println!("{} moved to ({}, {})", player.name, player.x, player.y);
                        }
                    } else if msg == "Shoot" {
                        let players = players_recv.lock().unwrap();

                        if let Some(shooter) = players.get(&src) {
                            let shooter_x = shooter.x;
                            let shooter_y = shooter.y;
                            let shooter_dir = shooter.direction;

                            // Find target
                            for (addr, target) in players.iter() {
                                if addr == &src {
                                    continue; // Skip self
                                }

                                let dx = target.x - shooter_x;
                                let dy = target.y - shooter_y;

                                let hit = match shooter_dir as i32 {
                                    0 => dx.abs() < 0.1 && dy < 0.0 && dy > -5.0,      // UP
                                    90 => dy.abs() < 0.1 && dx > 0.0 && dx < 5.0,      // RIGHT
                                    180 => dx.abs() < 0.1 && dy > 0.0 && dy < 5.0,     // DOWN
                                    270 => dy.abs() < 0.1 && dx < 0.0 && dx > -5.0,    // LEFT
                                    _ => false,
                                };

                                if hit {
                                    println!("{} hit {}", shooter.name, target.name);
                                    // Send hit notification to all players
                                    let msg = format!("Hit:{}", target.name);
                                    for addr in players.keys() {
                                        socket_recv.send_to(msg.as_bytes(), addr).unwrap();
                                    }
                                    break; // Only one target per shot
                                }
                            }
                        }
                    } else if msg.starts_with("Rotate:") {
                        let turn = msg.trim_start_matches("Rotate:");

                        let mut players = players_recv.lock().unwrap();
                        if let Some(player) = players.get_mut(&src) {
                            match turn {
                                "LEFT" => {
                                    player.direction = (player.direction - 90.0).rem_euclid(360.0);
                                }
                                "RIGHT" => {
                                    player.direction = (player.direction + 90.0).rem_euclid(360.0);
                                }
                                _ => {
                                    println!("Invalid rotation: {}", turn);
                                }
                            }

                            println!("{} rotated to {}°", player.name, player.direction);
                        }
                    }


                }
            }

            thread::sleep(Duration::from_millis(10));
        }
    });
    loop {
        let players_guard = players.lock().unwrap();

        let mut update_msg = String::from("Update:");
        for player in players_guard.values() {
            let entry = format!("{},{},{},{}|", player.name, player.x, player.y, player.direction);
            update_msg.push_str(&entry);
        }
        update_msg.pop(); // Remove the trailing '|'

        for addr in players_guard.keys() {
            socket.send_to(update_msg.as_bytes(), addr)?;
        }

        drop(players_guard); // Release lock early
        thread::sleep(Duration::from_millis(50)); // ~20 FPS broadcast
    }
}
