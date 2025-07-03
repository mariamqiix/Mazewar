mod game;

use game::map::GameMap;
use game::player::Player;
use game::raycaster;
use std::io::{self, Write};
use std::net::UdpSocket;
use std::time::{Duration, Instant};

use sdl2::event::Event;
use sdl2::keyboard::Keycode;
use sdl2::pixels::Color;
use sdl2::rect::Rect;
use sdl2::render::TextureCreator;
use sdl2::render::TextureQuery;
use sdl2::ttf::Font;
use sdl2::video::WindowContext;

fn parse_server_message(msg: &str, _: &str) -> Option<(GameMap, Vec<Player>)> {
    let mut width = 0;
    let mut height = 0;
    let mut grid: Vec<String> = Vec::new();
    let mut players: Vec<Player> = Vec::new();

    for line in msg.lines() {
        println!("[Received] -> {}", line); // Debug print
        if let Some(raw) = line.strip_prefix("Maze:") {
            let mut parts = raw.split('|');
            if let Some(dim) = parts.next() {
                let dims: Vec<&str> = dim.split(',').collect();
                if dims.len() == 2 {
                    width = dims[0].parse().ok()?;
                    height = dims[1].parse().ok()?;
                }
            }
            grid = parts.map(|s| s.to_string()).collect();
        } else if let Some(data) = line.strip_prefix("Update:") {
            println!("[Received Update] -> {}", line); // Debug print
            for entry in data.split(':') {
                let parts: Vec<&str> = entry.split(',').collect();
                if parts.len() >= 5 {
                    let name = parts[0].trim().to_string();
                    let x = parts[1].parse().unwrap_or(0.0);
                    let y = parts[2].parse().unwrap_or(0.0);
                    let rotation = parts[3].parse().unwrap_or(0.0);
                    let health = parts[4].parse().unwrap_or(100);
                    print!(
                        "[Update] Player: {}, X: {:.2}, Y: {:.2}, Rotation: {:.2}, Health: {}\n",
                        name, x, y, rotation, health
                    ); // Debug print

                    players.push(Player {
                        name,
                        x,
                        y,
                        rotation,
                        health,
                        alive: true,
                    });
                }
            }
        } else if let Some(data) = line.strip_prefix("Spawn:") {
            println!("[Received Spawn] -> {}", line); // Debug print
            for entry in data.split(';') {
                let parts: Vec<&str> = entry.split(',').collect();
                if parts.len() >= 5 {
                    let name = parts[0].trim().to_string();
                    let x = parts[1].parse().unwrap_or(0.0);
                    let y = parts[2].parse().unwrap_or(0.0);
                    let rotation = parts[3].parse().unwrap_or(0.0);
                    let health = parts[4].parse().unwrap_or(100);

                    players.push(Player {
                        name,
                        x,
                        y,
                        rotation,
                        health,
                        alive: true,
                    });
                }
            }
        }
    }
    for p in &players {
        println!("-> Player from server: '{}'", p.name);
    }

    if !grid.is_empty() && width > 0 && height > 0 {
        Some((
            GameMap {
                width,
                height,
                grid,
            },
            players,
        ))
    } else if !players.is_empty() {
        Some((
            GameMap {
                width: 0,
                height: 0,
                grid: vec![],
            },
            players,
        ))
    } else {
        None
    }
}

fn main() -> Result<(), String> {
    // === User Input ===
    print!("Enter server IP (e.g., 127.0.0.1:34254): ");
    io::stdout().flush().unwrap();
    let mut ip = String::new();
    io::stdin().read_line(&mut ip).unwrap();

    print!("Enter your username: ");
    io::stdout().flush().unwrap();
    let mut username = String::new();
    io::stdin().read_line(&mut username).unwrap();

    let ip = ip.trim().to_string();
    let username = username.trim().to_string();

    // === Networking ===
    let socket = UdpSocket::bind("0.0.0.0:0").expect("bind failed");
    socket.connect(&ip).expect("connect failed");
    socket.set_nonblocking(true).ok();
    let join_msg = format!("Join:{}:1", username);
    socket.send(join_msg.as_bytes()).ok();

    // === SDL2 Setup ===
    let sdl_context = sdl2::init()?;
    let video = sdl_context.video()?;
    let ttf_context = sdl2::ttf::init().map_err(|e| e.to_string())?;
    let window = video
        .window("Maze FPS", 800, 600)
        .position_centered()
        .build()
        .unwrap();
    let mut canvas = window.into_canvas().build().unwrap();
    let texture_creator: TextureCreator<WindowContext> = canvas.texture_creator();

    let font: Font = ttf_context.load_font("assets/font.ttf", 16).unwrap();
    let mut event_pump = sdl_context.event_pump()?;

    // === Game State ===
    let mut map: Option<GameMap> = None;
    let mut players: Vec<Player> = Vec::new();
    let mut frame_count = 0;
    let mut fps = 0;
    let mut last_fps_time = Instant::now();

    'running: loop {
        // === Input Handling ===
        for event in event_pump.poll_iter() {
            match event {
                Event::Quit { .. } => break 'running,
                Event::KeyDown {
                    keycode: Some(key), ..
                } => {
                    if let Some(dir) = match key {
                        Keycode::W => Some("Move:UP"),
                        Keycode::S => Some("Move:DOWN"),
                        Keycode::A => Some("Move:LEFT"),
                        Keycode::D => Some("Move:RIGHT"),
                        Keycode::Q => Some("Rotate:LEFT"),
                        Keycode::E => Some("Rotate:RIGHT"),
                        Keycode::Space => Some("Shoot"),
                        _ => None,
                        // } {

                        //     print!("Sending: {}", dir);
                        //     let msg = format!("{}", dir); // Case-sensitive!
                        //     socket.send(msg.as_bytes()).ok();
                        // }
                    } {
                        for p in &mut players {
                            if p.name == username {
                                if let Some(ref current_map) = map {
                                    if p.update(dir, current_map) {
                                        // Include x, y, and rotation in the message
                                        let msg = format!(
                                            "{}:{:.2}:{:.2}:{:.2}",
                                            dir, p.x, p.y, p.rotation
                                        );
                                        socket.send(msg.as_bytes()).ok();
                                        println!("Sent: {}", msg);
                                    }
                                }
                            }
                        }
                    }
                }
                _ => {}
            }
        }

        // === Receive Data from Server ===
        let mut buf = [0u8; 4096];
        if let Ok(size) = socket.recv(&mut buf) {
            let msg = String::from_utf8_lossy(&buf[..size]);
            let parsed = parse_server_message(&msg, &username);
            if let Some((new_map, new_players)) = parsed {
                if !new_map.grid.is_empty() {
                    map = Some(new_map); // Update only if a new maze is received
                }
                players = new_players; // Always update players
                for p in &players {
                    println!("-> Player from server: '{}'", p.name);
                }
            }
        }

        // === Render Scene ===
        canvas.set_draw_color(Color::RGB(0, 0, 0));
        canvas.clear();

        if let Some(ref m) = map {
            // Draw Maze
            // for (y, row) in m.grid.iter().enumerate() {
            //     for (x, ch) in row.chars().enumerate() {
            //         if ch == '#' {
            //             canvas.set_draw_color(Color::RGB(60, 60, 60));
            //             let rect = Rect::new((x * 20) as i32, (y * 20) as i32, 20, 20);
            //             canvas.fill_rect(rect).ok();
            //         }
            //     }
            // }
            // for p in &players {
            //     println!("-> Player from server: '{}'", p.name);
            // }
            // println!("-> Looking for player: '{}'", username);

            if let Some(player) = players
                .iter()
                .find(|p| p.name.trim().eq_ignore_ascii_case(&username))
            {
                raycaster::render_scene(&mut canvas, m, player, players.clone());
            }

            // // Draw Players
            // for p in &players {
            //     canvas.set_draw_color(if p.name == username {
            //         Color::RGB(0, 255, 0)
            //     } else {
            //         Color::RGB(255, 0, 0)
            //     });
            //     let rect = Rect::new((p.x * 20.0) as i32, (p.y * 20.0) as i32, 20, 20);
            //     canvas.fill_rect(rect).ok();
            // }

            // Draw MiniMap
            let mini_size = 200;
            let offset_x = 800 - mini_size - 20;
            let offset_y = 600 - mini_size - 20;
            let cell_w = mini_size as f32 / m.width as f32;
            let cell_h = mini_size as f32 / m.height as f32;

            canvas.set_draw_color(Color::RGB(20, 20, 20));
            canvas
                .fill_rect(Rect::new(
                    offset_x as i32,
                    offset_y as i32,
                    mini_size,
                    mini_size,
                ))
                .ok();

            for (y, row) in m.grid.iter().enumerate() {
                for (x, ch) in row.chars().enumerate() {
                    if ch == '#' {
                        canvas.set_draw_color(Color::RGB(100, 100, 100));
                        let rect = Rect::new(
                            (offset_x as f32 + x as f32 * cell_w) as i32,
                            (offset_y as f32 + y as f32 * cell_h) as i32,
                            cell_w as u32,
                            cell_h as u32,
                        );
                        canvas.fill_rect(rect).ok();
                    }
                }
            }

            for p in &players {
                canvas.set_draw_color(if p.name == username {
                    Color::RGB(0, 255, 0)
                } else {
                    Color::RGB(255, 0, 0)
                });
                let rect = Rect::new(
                    (offset_x as f32 + p.x as f32 * cell_w) as i32,
                    (offset_y as f32 + p.y as f32 * cell_h) as i32,
                    cell_w as u32,
                    cell_h as u32,
                );
                canvas.fill_rect(rect).ok();
            }
        }

        // === FPS Calculation ===
        frame_count += 1;
        let now = Instant::now();
        if now.duration_since(last_fps_time) >= Duration::from_secs(1) {
            fps = frame_count;
            frame_count = 0;
            last_fps_time = now;
        }

        // Draw FPS on screen
        let fps_text = format!("FPS: {}", fps);
        let surface = font
            .render(&fps_text)
            .blended(Color::RGB(255, 255, 255))
            .map_err(|e| e.to_string())?;
        let texture: sdl2::render::Texture<'_> = texture_creator
            .create_texture_from_surface(&surface)
            .map_err(|e| e.to_string())?;
        let TextureQuery { width, height, .. } = texture.query();
        let target = Rect::new(10, 10, width, height);
        canvas.copy(&texture, None, Some(target)).ok();

        canvas.present();
        std::thread::sleep(Duration::from_millis(16)); // ~60 FPS
    }

    Ok(())
}
