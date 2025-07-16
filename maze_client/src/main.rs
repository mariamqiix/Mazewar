mod game;

use game::map::GameMap;
use game::player::Player;
use game::projectile::Projectile;
use std::collections::HashSet;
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
use crate::game::raycaster::raycast_for_projectile_range;
mod helper;
use helper::*;

use crate::game::raycaster::{Alert, AlertType, create_alert, render_scene_with_alerts};

#[allow(unused_assignments)]
fn main() -> Result<(), String> {
    let ip = get_valid_ip();
    let mut username = String::new(); // Declare username here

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
                //println!("[Client Received] {}", msg); // Debug print
                if msg.starts_with("MapStatus:") {
                    let status_str = msg.trim_start_matches("MapStatus:");
                    map_already_generated = status_str == "true";
                    received_map_status = true;
                } else {
                    println!("⚠️ Received non-MapStatus message during query: {}", msg);
                }
            }
            Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(1)); // Small sleep to prevent busy-waiting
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

    // --- Start of the username input loop ---
    'username_loop: loop {
        username = get_valid_username(); // Get username inside the loop

        let join_msg = format!("Join:{}:{}", username, difficulty);
        socket.send(join_msg.as_bytes()).ok();

        // Wait for welcome or error response
        loop {
            match socket.recv(&mut buf) {
                Ok(size) => {
                    let msg = String::from_utf8_lossy(&buf[..size]);
                    if msg.starts_with("Welcome:") {
                        println!("✅ Connected to server as '{}'", username);
                        break 'username_loop; // Successfully joined, break out of username loop
                    } else if msg.starts_with("Error:UsernameTaken") {
                        println!("❌ That username is already taken. Please choose another.");
                        // This will cause the outer 'username_loop to re-iterate
                        continue 'username_loop;
                    } else if msg.starts_with("Error:UsernameEmpty") {
                        println!("❌ Username cannot be empty. Please choose another.");
                        continue 'username_loop;
                    } else if msg.starts_with("ServerFull") {
                        println!("❌ Server is full. Try again later.");
                        return Err("Server full".into()); // Exit if server is full
                    } else {
                        println!("⚠️ Received unexpected message during join: {}", msg);
                        // For other unexpected messages during join, you might want to retry username or exit
                        // For now, let's assume it's a transient issue and retry username.
                        continue 'username_loop;
                    }
                }
                Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    std::thread::sleep(Duration::from_millis(100));
                }
                Err(e) => {
                    println!("❌ Error receiving response during join: {}", e);
                    return Err("Connection failed during join".into()); // Exit on critical connection error
                }
            }
        }
    } // --- End of the username input loop ---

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
    let mut active_alerts: Vec<Alert> = Vec::new();
    let mut killed = false;
    let mut is_winner = false;

    // NEW: Variable to control the game loop for the eliminated player
    let mut game_active = true;

    'running: loop {
        let current_frame_time = Instant::now();
        let mut delta_time = current_frame_time
            .duration_since(last_frame_time)
            .as_secs_f32();
        delta_time = delta_time.min(0.05); // Cap delta_time to 50ms

        last_frame_time = current_frame_time;

        // --- Input Handling ---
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
                    // Always allow exiting with Escape
                    if key == Keycode::Escape {
                        let _ = socket.send(b"Exit"); // Notify server we're leaving
                        break 'running;
                    }

                    // Only process game input if the game is active
                    if game_active {
                        match key {
                            Keycode::W | Keycode::A | Keycode::S | Keycode::D => {
                                // Add movement keys to the set
                                keys_pressed.insert(key);
                            }
                            Keycode::Q | Keycode::E => {
                                // Add rotation keys to the set
                                keys_pressed.insert(key);
                            }
                            Keycode::Space if !repeat => {
                                // Handle projectile firing only on initial press (no repeat)
                                if let Some(ref current_map) = map {
                                    let player_data_for_raycast = players.iter().find(|p| p.name == username).map(|p| {
                                        (
                                            p.x as f32 + 0.5,
                                            p.y as f32 + 0.5,
                                            p.rotation.cos(),
                                            p.rotation.sin(),
                                            p.name.clone(),
                                            p.is_shooting,
                                        )
                                    });

                                    if let Some((px, py, fire_dir_x, fire_dir_y, player_name_clone, player_already_shooting)) = player_data_for_raycast {
                                        if !player_already_shooting {
                                            let spawn_offset = 0.6;
                                            let max_projectile_range = raycast_for_projectile_range(
                                                px,
                                                py,
                                                fire_dir_x,
                                                fire_dir_y,
                                                &current_map,
                                                &players,
                                                &player_name_clone,
                                                100000.0,
                                            );
                                            println!("{}", max_projectile_range); // Consider removing this debug print during normal gameplay
                                            let start_x = px + fire_dir_x * spawn_offset;
                                            let start_y = py + fire_dir_y * spawn_offset;

                                            let new_projectile = Projectile::new(
                                                start_x,
                                                start_y,
                                                fire_dir_x,
                                                fire_dir_y,
                                                max_projectile_range,
                                                Color::RGB(255, 165, 0),
                                                username.clone(),
                                            );
                                            active_projectiles.push(new_projectile);

                                            if let Some(current_player) = players.iter_mut().find(|p| p.name == username) {
                                                current_player.is_shooting = true;
                                                println!("Fired projectile!");
                                                let msg = format!(
                                                    "Shoot:{:.2}:{:.2}:{:.2}:{:.2}:{:.2}:{}:{}:{}:{}",
                                                    start_x, start_y, fire_dir_x, fire_dir_y, max_projectile_range,
                                                    255, 165, 0, username
                                                );
                                                socket.send(msg.as_bytes()).ok();
                                            }
                                        }
                                    }
                                }
                            }
                            _ => {
                                // Ignore any other key presses
                            }
                        }
                    }
                }
                Event::KeyUp {
                    keycode: Some(key), ..
                } => {
                    if game_active {
                        match key {
                            Keycode::W | Keycode::A | Keycode::S | Keycode::D => {
                                keys_pressed.remove(&key);
                            }
                            Keycode::Q | Keycode::E => {
                                keys_pressed.remove(&key);
                            }
                            Keycode::Space => {
                                if let Some(player_idx) = players.iter().position(|p| p.name == username) {
                                    players[player_idx].is_shooting = false;
                                }
                            }
                            _ => {
                                // Ignore any other key releases
                            }
                        }
                    }
                }
                _ => {
                    // Ignore all other event types (e.g., mouse events, window events)
                }
            }
        }

        // --- Game Logic Update (Player Movement/Rotation based on held keys) ---
        // Only update player movement if the game is active for this client
        if game_active {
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
                        // Handle 'E' for Rotate:RIGHT (removed 'R')
                        if keys_pressed.contains(&Keycode::E) {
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
        }

        // --- Receive Data from Server ---
        let mut buf = [0u8; 4096];
        if let Ok(size) = socket.recv(&mut buf) {
            let msg = String::from_utf8_lossy(&buf[..size]);
            if !(msg.starts_with("Shoot:"))
                && !msg.starts_with("YouWereHit:")
                && !msg.starts_with("Eliminated:")
                && !msg.starts_with("YouWin")
            {
                let parsed = parse_server_message(&msg, &username);
                if let Some((new_map, new_players)) = parsed {
                    if !new_map.grid.is_empty() {
                        map = Some(new_map); // Update only if a new maze is received
                    }
                    players = new_players; // Always update players
                }
            } else if let Some(data) = msg.strip_prefix("Shoot:") {
                let parts: Vec<&str> = data.split(':').collect();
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
            } else if msg.starts_with("YouWereHit:") {
                active_alerts.push(create_alert("You got a hit!", AlertType::Info));
            } else if let Some(elim_data) = msg.strip_prefix("Eliminated:") {
                let eliminated_player_name = elim_data.trim().to_string();
                println!("Player '{}' was eliminated!", eliminated_player_name);

                // Remove the player from the local list
                players.retain(|p| p.name != eliminated_player_name);
                println!("Remaining players: {:?}", players.iter().map(|p| &p.name).collect::<Vec<&String>>());

                // Create an alert for everyone
                active_alerts.push(create_alert(
                    &format!("{} has been eliminated!", eliminated_player_name),
                    AlertType::Warning,
                ));

                // If *this* client was eliminated, set game_active to false
                if eliminated_player_name == username {
                    game_active = false;
                    println!("You were eliminated! Game Over.");
                    killed = true; // Use the existing 'killed' flag for transition to game over screen
                }
            } else if let Some(data) = msg.strip_prefix("YouKilled:") {
                let parts: Vec<&str> = data.split(':').collect();
                if parts.len() >= 1 {
                    let victim_name = parts[0].to_string();
                    active_alerts.push(create_alert(
                        &format!("You killed {}!", victim_name),
                        AlertType::Info,
                    ));
                }
            } else if msg.trim() == "YouWin" {
                println!("🎉 You are the last player standing! You win!");
                is_winner = true;
                game_active = false;
            } else {
                println!("⚠️ Received unexpected message: {}", msg);
            }
        }
        // --- Game Logic Update (Projectiles) ---
        // Only update projectiles if the game is active
        if game_active {
            if let Some(ref m) = map {
                // Update all active projectiles
                for projectile in active_projectiles.iter_mut() {
                    projectile.update(delta_time, m, &players);
                }
                // Remove dead projectiles
                active_projectiles.retain(|p| p.alive);
            }
        }
        active_alerts.retain_mut(|alert| alert.update(delta_time));

        // --- Render Scene ---
        canvas.set_draw_color(Color::RGB(0, 0, 0));
        canvas.clear();

        if game_active {
            if let Some(ref m) = map {
                if let Some(player) = players
                    .iter()
                    .find(|p| p.name.trim().eq_ignore_ascii_case(&username))
                {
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

                if let Some(current_player) = players.iter().find(|p| p.name == username) {
                    canvas.set_draw_color(Color::RGB(0, 255, 0)); // Green for current player
                    let rect = Rect::new(
                        (offset_x as f32 + current_player.x as f32 * cell_w) as i32,
                        (offset_y as f32 + current_player.y as f32 * cell_h) as i32,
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
        } else {
            canvas.set_draw_color(Color::RGB(0, 0, 0));
            canvas.clear();

            // Set message and color based on game outcome
            let (main_text, main_color) = if is_winner {
                ("YOU WIN!", Color::RGB(0, 255, 0)) // Green
            } else {
                ("GAME OVER!", Color::RGB(255, 0, 0)) // Red
            };

            // Render main message
            let main_surface = font
                .render(main_text)
                .blended(main_color)
                .map_err(|e| e.to_string())?;
            let main_texture = texture_creator
                .create_texture_from_surface(&main_surface)
                .map_err(|e| e.to_string())?;
            let TextureQuery { width, height, .. } = main_texture.query();
            let main_rect = Rect::new((800 - width) as i32 / 2, (600 - height) as i32 / 2 - 30, width, height);
            canvas.copy(&main_texture, None, Some(main_rect)).ok();

            // Render exit message (shared)
            let exit_message = "Press esc to exit..";
            let exit_surface = font
                .render(exit_message)
                .blended(Color::RGB(200, 200, 200))
                .map_err(|e| e.to_string())?;
            let exit_texture = texture_creator
                .create_texture_from_surface(&exit_surface)
                .map_err(|e| e.to_string())?;
            let TextureQuery { width: exit_w, height: exit_h, .. } = exit_texture.query();
            let exit_rect = Rect::new((800 - exit_w) as i32 / 2, (600 - exit_h) as i32 / 2 + 30, exit_w, exit_h);
            canvas.copy(&exit_texture, None, Some(exit_rect)).ok();

        }

        // --- FPS Calculation ---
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
    }

    Ok(())
}