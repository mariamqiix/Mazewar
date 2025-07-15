mod game;

use game::map::GameMap;
use game::player::Player;
use game::projectile::Projectile;
use game::raycaster;
use std::collections::HashSet;
use std::io::{self, Write};
use std::net::{SocketAddr, UdpSocket};
use std::process::exit;
use std::time::{Duration, Instant};

use sdl2::event::Event;
use sdl2::keyboard::Keycode;
use sdl2::pixels::Color;
use sdl2::rect::Rect;
use sdl2::render::TextureCreator;
use sdl2::render::TextureQuery;
use sdl2::ttf::Font;
use sdl2::video::WindowContext;

use crate::game::raycaster::{Alert, AlertType, create_alert, render_scene_with_alerts};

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
                        is_shooting: false, // This will be set by client input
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
                    println!(
                        "[Spawn] Player: {}, X: {:.2}, Y: {:.2}, Rotation: {:.2}, Health: {}\n",
                        name, x, y, rotation, health
                    ); // Debug print
                    players.push(Player {
                        name,
                        x,
                        y,
                        rotation,
                        health,
                        alive: true,
                        is_shooting: false, // This will be set by client input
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

fn get_valid_ip() -> String {
    loop {
        print!("Enter server IP (e.g., 127.0.0.1:34254): ");
        io::stdout().flush().unwrap();
        let mut ip = String::new();
        io::stdin().read_line(&mut ip).unwrap();
        let ip = ip.trim().to_string();
        if let Ok(_) = ip.parse::<SocketAddr>() {
            return ip;
        } else {
            println!(
                "❌ Invalid IP address or port. Please enter a valid format like 127.0.0.1:34254"
            );
        }
    }
}

fn get_valid_username() -> String {
    loop {
        print!("Enter your username (1–10 chars): ");
        io::stdout().flush().unwrap();
        let mut username = String::new();
        io::stdin().read_line(&mut username).unwrap();
        let username = username.trim().to_string();
        if username.is_empty() {
            println!("❌ Username cannot be empty.");
        } else if username.len() > 10 {
            println!("❌ Username too long (max 10 characters).");
        } else {
            return username;
        }
    }
}

fn get_difficulty() -> u8 {
    loop {
        print!("Enter difficulty level (1 = Easy, 2 = Medium, 3 = Hard): ");
        io::stdout().flush().unwrap();
        let mut diff = String::new();
        io::stdin().read_line(&mut diff).unwrap();
        match diff.trim().parse::<u8>() {
            Ok(1..=3) => return diff.trim().parse().unwrap(),
            _ => println!("❌ Please enter a valid number (1–3)."),
        }
    }
}

fn main() -> Result<(), String> {
    let ip = get_valid_ip();
    let username = get_valid_username();

    // Bind to a local socket and connect to the server
    let socket = UdpSocket::bind("0.0.0.0:0").expect("❌ Failed to bind to local socket");
    socket.connect(&ip).expect("❌ Failed to connect to server");
    socket.set_nonblocking(true).ok();

    // --- NEW: Check if map is already generated on the server ---
    let mut map_already_generated = false;
    let query_map_msg = "IsMapGenerated";
    println!("Querying server for map status...");
    if let Err(e) = socket.send(query_map_msg.as_bytes()) {
        eprintln!("❌ Error sending IsMapGenerated query: {}", e);
        return Err(format!("Failed to send map query: {}", e));
    }

    let mut buf = [0u8; 1024];
    let mut received_map_status = false;
    let start_wait_time = Instant::now();
    let timeout = Duration::from_secs(5); // Wait up to 5 seconds for map status

    while !received_map_status && start_wait_time.elapsed() < timeout {
        match socket.recv(&mut buf) {
            Ok(size) => {
                let msg = String::from_utf8_lossy(&buf[..size]);
                println!("[Client Received] {}", msg); // Debug print
                if msg.starts_with("MapStatus:") {
                    let status_str = msg.trim_start_matches("MapStatus:");
                    map_already_generated = status_str == "true";
                    received_map_status = true;
                } else {
                    // This could be another message, like an initial Update.
                    // For now, just print and keep waiting for MapStatus.
                    println!("⚠️ Received non-MapStatus message during query: {}", msg);
                }
            }
            Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(50)); // Small sleep to prevent busy-waiting
            }
            Err(e) => {
                eprintln!("❌ Error receiving map status response: {}", e);
                return Err(format!("Failed to receive map status: {}", e));
            }
        }
    }

    if !received_map_status {
        println!("⚠️ Timed out waiting for map status. Assuming no map generated.");
        map_already_generated = false; // Default to false if no response
    }

    // First player selects difficulty
    let mut difficulty: u8 = 1;

    // Use the `map_already_generated` flag to decide on difficulty prompt
    if map_already_generated {
        println!("💡 A game is already in progress. Joining with existing map difficulty.");
        // We don't need to ask for difficulty if a map already exists;
        // the server will use its existing difficulty.
    } else {
        println!("🚀 You'll be the first player to join and generate a new map!");
        difficulty = get_difficulty();
        // You could, if desired, set a flag here to remember if this client
        // was the one who initiated map generation.
    }

    let join_msg = format!("Join:{}:{}", username, difficulty);
    socket.send(join_msg.as_bytes()).ok();

    // Wait for welcome or error response (existing logic)
    // ... (rest of your main function remains the same)
    loop {
        match socket.recv(&mut buf) {
            Ok(size) => {
                let msg = String::from_utf8_lossy(&buf[..size]);
                if msg.starts_with("Welcome:") {
                    println!("✅ Connected to server as '{}'", username);
                    break;
                } else if msg.starts_with("Error:UsernameTaken") {
                    println!("❌ That username is already taken.");
                    return Err("Username taken".into());
                } else if msg.starts_with("Error:UsernameEmpty") {
                    println!("❌ Username cannot be empty.");
                    return Err("Username empty".into());
                } else if msg.starts_with("ServerFull") {
                    println!("❌ Server is full. Try again later.");
                    return Err("Server full".into());
                } else {
                    println!("⚠️ Received unexpected message during join: {}", msg);
                }
            }
            Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(100));
            }
            Err(e) => {
                println!("❌ Error receiving response: {}", e);
                return Err("Connection failed".into());
            }
        }
    }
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
    let mut active_projectiles: Vec<Projectile> = Vec::new(); // Vector to hold active projectiles
    let mut keys_pressed: HashSet<Keycode> = HashSet::new(); // For continuous input tracking
    let mut frame_count = 0;
    let mut fps = 0;
    let mut last_fps_time = Instant::now();
    let mut last_frame_time = Instant::now(); // For delta_time calculation
    let mut last_time = std::time::Instant::now();
    let mut active_alerts: Vec<Alert> = Vec::new();
    let current_time = std::time::Instant::now();
    let delta_time = current_time.duration_since(last_time).as_secs_f32();
    let mut killed = false;

    last_time = current_time;
    let killed_at = std::time::Instant::now();
    'running: loop {
        let current_frame_time = Instant::now();
        let delta_time = current_frame_time
            .duration_since(last_frame_time)
            .as_secs_f32();
        last_frame_time = current_frame_time;

        // === Input Handling ===
        for event in event_pump.poll_iter() {
            match event {
                Event::Quit { .. } => {
                    let _ = socket.send(b"Exit"); // Notify server we're leaving
                    break 'running;
                }
                Event::KeyDown {
                    keycode: Some(key),
                    repeat,
                    ..
                } => {
                    // Always add key to set, regardless of repeat status
                    keys_pressed.insert(key);

                    // Handle projectile firing only on initial press (no repeat)
                    if key == Keycode::Space && !repeat {
                        if let Some(_) = map {
                            if let Some(player_idx) =
                                players.iter().position(|p| p.name == username)
                            {
                                let current_player = &mut players[player_idx];

                                // Only create a projectile if the player is not already shooting
                                if !current_player.is_shooting {
                                    // NEW: Spawn projectile slightly in front of the player
                                    let spawn_offset = 0.6; // This value should be slightly larger than player_hit_radius (0.4)
                                    let px = current_player.x as f32 + 0.5;
                                    let py = current_player.y as f32 + 0.5;
                                    let fire_dir_x = current_player.rotation.cos();
                                    let fire_dir_y = current_player.rotation.sin();
                                    let max_projectile_range = 20.0; // Same as max_render_depth for now

                                    let start_x = px + fire_dir_x * spawn_offset;
                                    let start_y = py + fire_dir_y * spawn_offset;

                                    let new_projectile = Projectile::new(
                                        start_x, // Updated start X
                                        start_y, // Updated start Y
                                        fire_dir_x,
                                        fire_dir_y,
                                        max_projectile_range,
                                        Color::RGB(255, 165, 0), // Orange color for projectile
                                        username.clone(),
                                    );
                                    active_projectiles.push(new_projectile);
                                    current_player.is_shooting = true; // Mark player as shooting
                                    println!("Fired projectile!");
                                    let msg = format!(
                                        "Shoot:{:.2}:{:.2}:{:.2}:{:.2}:{:.2}:{}:{}:{}:{}",
                                        start_x,
                                        start_y,
                                        fire_dir_x,
                                        fire_dir_y,
                                        max_projectile_range,
                                        255,
                                        165,
                                        0,
                                        username
                                    );
                                    socket.send(msg.as_bytes()).ok();
                                }
                            }
                        }
                    }
                }
                Event::KeyUp {
                    keycode: Some(key), ..
                } => {
                    keys_pressed.remove(&key); // Remove key from set when released

                    // Reset shooting state when spacebar is released
                    if key == Keycode::Space {
                        if let Some(player_idx) = players.iter().position(|p| p.name == username) {
                            players[player_idx].is_shooting = false;
                        }
                    }
                }
                _ => {}
            }
        }

        // === Game Logic Update (Player Movement/Rotation based on held keys) ===
        if let Some(ref mut current_map) = map {
            if let Some(player_idx) = players.iter().position(|p| p.name == username) {
                let current_player = &mut players[player_idx];
                let mut player_moved_or_rotated = false; // Flag to track if we need to send an update
                let mut dir = "";
                // Process movement inputs
                if !killed {
                    if keys_pressed.contains(&Keycode::W) {
                        if current_player.update("Move:UP", current_map) {
                            player_moved_or_rotated = true;
                            dir = "UP";
                        }
                    }
                    if keys_pressed.contains(&Keycode::S) {
                        if current_player.update("Move:DOWN", current_map) {
                            player_moved_or_rotated = true;
                            dir = "DOWN";
                        }
                    }
                    if keys_pressed.contains(&Keycode::A) {
                        if current_player.update("Move:LEFT", current_map) {
                            player_moved_or_rotated = true;
                            dir = "LEFT";
                        }
                    }
                    if keys_pressed.contains(&Keycode::D) {
                        if current_player.update("Move:RIGHT", current_map) {
                            player_moved_or_rotated = true;
                            dir = "RIGHT";
                        }
                    }

                    // Process rotation inputs
                    if keys_pressed.contains(&Keycode::Q) {
                        if current_player.update("Rotate:LEFT", current_map) {
                            player_moved_or_rotated = true;
                        }
                    }
                    // Handle 'E' and 'R' for Rotate:RIGHT
                    if keys_pressed.contains(&Keycode::E) || keys_pressed.contains(&Keycode::R) {
                        if current_player.update("Rotate:RIGHT", current_map) {
                            player_moved_or_rotated = true;
                        }
                    }

                    // Send update to server only if player moved or rotated
                    if player_moved_or_rotated {
                        let msg = format!(
                            "Move:{}:{:.2}:{:.2}:{:.2}", // Using "Move" prefix for combined updates
                            dir, current_player.x, current_player.y, current_player.rotation
                        );
                        socket.send(msg.as_bytes()).ok();
                        // println!("Sent: {}", msg); // Uncomment for verbose debugging
                    }
                }
            }
        }

        // === Receive Data from Server ===
        let mut buf = [0u8; 4096];
        if let Ok(size) = socket.recv(&mut buf) {
            let msg = String::from_utf8_lossy(&buf[..size]);
            if !(msg.starts_with("Shoot:"))
                && !msg.starts_with("Hit:")
                && !msg.starts_with("Killed:")
            {
                let parsed = parse_server_message(&msg, &username);
                if let Some((new_map, new_players)) = parsed {
                    if !new_map.grid.is_empty() {
                        map = Some(new_map); // Update only if a new maze is received
                    }
                    players = new_players; // Always update players
                    // Note: The server-sent `is_shooting` will likely not be accurate for client-side visual projectile.
                    // The client will manage its own `is_shooting` for local projectile creation.
                    for p in &players {
                        println!("-> Player from server: '{}'", p.name);
                    }
                }
            } else if let Some(data) = msg.strip_prefix("Shoot:") {
                let parts: Vec<&str> = data.split(':').collect();
                print!("[Received Shoot] -> {}\n", msg); // Debug print 
                if parts.len() >= 5 {
                    let start_x = parts[0].parse().unwrap_or(0.0);
                    let start_y = parts[1].parse().unwrap_or(0.0);
                    let dir_x = parts[2].parse().unwrap_or(0.0);
                    let dir_y = parts[3].parse().unwrap_or(0.0);
                    let max_range = parts[4].parse().unwrap_or(20.0);
                    let color = Color::RGB(
                        parts
                            .get(5)
                            .and_then(|s| s.parse::<u8>().ok())
                            .unwrap_or(255),
                        parts
                            .get(6)
                            .and_then(|s| s.parse::<u8>().ok())
                            .unwrap_or(165),
                        parts.get(7).and_then(|s| s.parse::<u8>().ok()).unwrap_or(0),
                    );
                    let owner_name = parts[8].to_string();

                    println!(
                        "[Shoot] Projectile: Start ({:.2}, {:.2}), Direction ({:.2}, {:.2}), Max Range: {:.2}, Color: {:?}, Owner: {}",
                        start_x, start_y, dir_x, dir_y, max_range, color, owner_name
                    ); // Debug print
                    for p in &mut players {
                        if p.name == owner_name {
                            p.is_shooting = true;
                        }
                    }

                    let projectile = Projectile::new(
                        start_x, start_y, dir_x, dir_y, max_range, color, owner_name,
                    );
                    active_projectiles.push(projectile);
                }
            } else if msg.starts_with("Hit:") {
                active_alerts.push(create_alert("you got a hit! health:50", AlertType::Info));
            } else if msg.starts_with("Killed:") {
                killed = true;
                active_alerts.push(create_alert(
                    &format!("you were killed!"),
                    AlertType::Warning,
                ));
            } else if let Some(data) = msg.strip_prefix("Killed:") {
                let parts: Vec<&str> = data.split(':').collect();
                if parts.len() >= 2 {
                    // let killer_name = parts[0].to_string();
                    let victim_name = parts[0].to_string();
                    active_alerts.push(create_alert(
                        &format!(" you killed {}", victim_name),
                        AlertType::Info,
                    ));
                }
                
            } else {
                println!("⚠️ Received unexpected message: {}", msg);
            }
        }
        // === Game Logic Update (Projectiles) ===
        if let Some(ref m) = map {
            // Update all active projectiles
            for projectile in active_projectiles.iter_mut() {
                projectile.update(delta_time, m, &players);
            }
            // Remove dead projectiles
            active_projectiles.retain(|p| p.alive);
        }
        active_alerts.retain_mut(|alert| alert.update(delta_time));

        // === Render Scene ===
        canvas.set_draw_color(Color::RGB(0, 0, 0));
        canvas.clear();

        if let Some(ref m) = map {
            if let Some(player) = players
                .iter()
                .find(|p| p.name.trim().eq_ignore_ascii_case(&username))
            {
                // Pass a slice instead of cloning the entire vector
                // Pass active_projectiles to render_scene
                // Render scene with alerts

                render_scene_with_alerts(
                    &mut canvas,
                    map.as_ref().unwrap(),
                    &player,
                    &players,
                    &mut active_projectiles,
                    &active_alerts,
                    Some(&font), // Pass the font
                );
            }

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
                            (cell_w as u32).try_into().unwrap(),
                            (cell_h as u32).try_into().unwrap(),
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
                    (cell_w as u32).try_into().unwrap(),
                    (cell_h as u32).try_into().unwrap(),
                );
                canvas.fill_rect(rect).ok();
            }

            // Draw Projectiles on MiniMap (Optional, for debugging)
            for proj in active_projectiles.iter() {
                canvas.set_draw_color(proj.color); // Use projectile's color
                let rect = Rect::new(
                    (offset_x as f32 + proj.x * cell_w) as i32,
                    (offset_y as f32 + proj.y * cell_h) as i32,
                    (cell_w as u32 / 2).max(1).try_into().unwrap(), // Smaller dot
                    (cell_h as u32 / 2).max(1).try_into().unwrap(), // Smaller dot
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
        if killed {
            let elapsed = killed_at.elapsed();
            if elapsed.as_secs_f32() > 10.0 && elapsed.as_secs_f32() < 10.0 {
                // Show alert 2 seconds before exit
                active_alerts.push(create_alert(
                    "Exiting game in 2 seconds...",
                    AlertType::Warning,
                ));
            }
            if elapsed.as_secs_f32() > 15.0 {
                std::process::exit(0);
            }
        }

        // Removed fixed sleep, relying on delta_time for updates and letting CPU run as fast as possible
        // std::thread::sleep(Duration::from_millis(16)); // ~60 FPS
    }

    Ok(())
}
