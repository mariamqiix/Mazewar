mod game;
use game::{map::GameMap, player::Player, projectile::Projectile};

use std::{collections::HashSet, net::UdpSocket, time::{Duration, Instant}};
use sdl2::{event::Event, keyboard::Keycode, pixels::Color, rect::Rect, 
        render::{TextureCreator, Texture, TextureQuery},ttf::Font, video::WindowContext};

mod helper;
use helper::*;

use crate::game::raycaster::{Alert, render_scene_with_alerts};

#[allow(unused_assignments)]
fn main() -> Result<(), String> {
    let ip = get_valid_ip();
    let mut username = String::new();

    let socket = UdpSocket::bind("0.0.0.0:0").expect("❌ Failed to bind to local socket");
    socket.connect(&ip).expect("❌ Failed to connect to server");
    socket.set_nonblocking(true).ok();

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
    let timeout = Duration::from_secs(5);

    while !received_map_status && start_wait_time.elapsed() < timeout {
        match socket.recv(&mut buf) {
            Ok(size) => {
                let msg = String::from_utf8_lossy(&buf[..size]);
                if msg.starts_with("MapStatus:") {
                    let status_str = msg.trim_start_matches("MapStatus:");
                    map_already_generated = status_str == "true";
                    received_map_status = true;
                } else {
                    println!("⚠️ Received non-MapStatus message during query: {}", msg);
                }
            }
            Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(1));
            }
            Err(e) => {
                eprintln!("❌ Error receiving map status response: {}", e);
                return Err(format!("Failed to receive map status: {}", e));
            }
        }
    }

    if !received_map_status {
        println!("⚠️ Timed out waiting for map status. Assuming no map generated.");
        map_already_generated = false;
    }

    let mut difficulty: u8 = 1;

    if map_already_generated {
        println!("💡 A game is already in progress. Joining with existing map difficulty.");
    } else {
        println!("🚀 You'll be the first player to join and generate a new map!");
        difficulty = get_difficulty();
    }

    // --- Start of the username input loop ---
    'username_loop: loop {
        username = get_valid_username();

        let join_msg = format!("Join:{}:{}", username, difficulty);
        socket.send(join_msg.as_bytes()).ok();
        loop {
            match socket.recv(&mut buf) {
                Ok(size) => {
                    let msg = String::from_utf8_lossy(&buf[..size]);
                    if msg.starts_with("Welcome:") {
                        println!("✅ Connected to server as '{}'", username);
                        break 'username_loop; // Successfully joined, break out of username loop
                    } else if msg.starts_with("Error:UsernameTaken") {
                        println!("❌ That username is already taken. Please choose another.");
                        continue 'username_loop;
                    } else if msg.starts_with("Error:UsernameEmpty") {
                        println!("❌ Username cannot be empty. Please choose another.");
                        continue 'username_loop;
                    } else if msg.starts_with("ServerFull") {
                        println!("❌ Server is full. Try again later.");
                        return Err("Server full".into());
                    } else {
                        println!("⚠️ Received unexpected message during join: {}", msg);
                        continue 'username_loop;
                    }
                }
                Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    std::thread::sleep(Duration::from_millis(100));
                }
                Err(e) => {
                    println!("❌ Error receiving response during join: {}", e);
                    return Err("Connection failed during join".into());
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
    let mut active_projectiles: Vec<Projectile> = Vec::new();
    let mut keys_pressed: HashSet<Keycode> = HashSet::new();
    let mut frame_count = 0;
    let mut fps = 0;
    let mut last_fps_time = Instant::now();
    let mut last_frame_time = Instant::now();
    let mut active_alerts: Vec<Alert> = Vec::new();
    let mut killed = false;
    let mut is_winner = false;

    // Variable to control the game loop for the eliminated player
    let mut game_active = true;

    // --- FPS Display Optimization Variables ---
    const TARGET_FPS: u32 = 60; // Aim for 60 FPS for smoother experience
    const FRAME_DURATION: Duration = Duration::from_micros(1_000_000 / TARGET_FPS as u64);
    let mut fps_texture: Option<Texture> = None;
    let mut last_displayed_fps = -1; // Initialize with an invalid value to force initial render

    // --- Game Over/Win Screen Text Textures ---
    let mut game_over_texture: Option<Texture> = None;
    let mut you_win_texture: Option<Texture> = None;
    let mut exit_message_texture: Option<Texture> = None;


    'running: loop {
        let frame_start_time = Instant::now(); // Mark the start of the frame

        let current_frame_time = Instant::now();
        let mut delta_time = current_frame_time
            .duration_since(last_frame_time)
            .as_secs_f32();
        delta_time = delta_time.min(0.05); // Cap delta_time to prevent large jumps

        last_frame_time = current_frame_time;

        // Input handling (moved outside the event poll loop for clarity, but still processes events)
        if !input_handling(&mut event_pump, &socket,&map, &mut players, &mut active_projectiles, &username, game_active, &mut keys_pressed) {
            break 'running; // Exit the game loop if escape is pressed
        }

        // --- Handle Key Presses (for continuous actions like movement) ---
        // The `input_handling` function already processes events, but this loop is for
        // handling key-down/key-up states for continuous movement.
        for event in event_pump.poll_iter() {
            match event {
                Event::Quit { .. } => {
                    println!("❌ Game closed by user.");
                    return Ok(());
                }
                Event::KeyDown { keycode, .. } => {
                    if let Some(key) = keycode {
                        keys_pressed.insert(key);
                    }
                }
                Event::KeyUp { keycode, .. } => {
                    if let Some(key) = keycode {
                        keys_pressed.remove(&key);
                    }
                }
                _ => {}
            }
        }

        // --- Player Movement and Actions ---
        if killed && game_active {
            println!("💀 You have been eliminated. Waiting for the game to end...");
            // When killed, still receive data to know game end state, but skip movement/rendering
            receive_data(
                &socket,
                &mut map,
                &mut players,
                &mut active_projectiles,
                &mut active_alerts,
                &username,
                &mut game_active,
                &mut killed,
                &mut is_winner,
            );
            // If game is over and player is killed, allow exiting
            if !game_active && keys_pressed.contains(&Keycode::Escape) {
                break 'running;
            }
            std::thread::sleep(Duration::from_millis(10)); // Small sleep to prevent busy-waiting
            continue; // Skip the rest of the loop if the player is killed
        }

        if game_active {
            if let Some(ref mut current_map) = map {
                if let Some(player_idx) = players.iter().position(|p| p.name == username) {
                    let current_player = &mut players[player_idx];
                    let mut player_moved_or_rotated = false;
                    let mut dir = ""; // This variable is only used if player_moved_or_rotated is true
                    if !killed { // Double check killed state, though handled by `continue` above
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

                        if keys_pressed.contains(&Keycode::Q) {
                            if current_player.update("Rotate:LEFT", current_map) {
                                player_moved_or_rotated = true;
                            }
                        }
                        if keys_pressed.contains(&Keycode::E) {
                            if current_player.update("Rotate:RIGHT", current_map) {
                                player_moved_or_rotated = true;
                            }
                        }

                        if player_moved_or_rotated {
                            let msg = format!(
                                "Move:{}:{:.2}:{:.2}:{:.2}",
                                dir, current_player.x, current_player.y, current_player.rotation
                            );
                            socket.send(msg.as_bytes()).ok();
                        }
                    }
                }
            }
        }

        // --- Receive Data from Server ---
        receive_data(
            &socket,
            &mut map,
            &mut players,
            &mut active_projectiles,
            &mut active_alerts,
            &username,
            &mut game_active,
            &mut killed,
            &mut is_winner,
        );

        if game_active {
            if let Some(ref m) = map {
                // Update all active projectiles
                for projectile in active_projectiles.iter_mut() {
                    projectile.update(delta_time, m, &players);
                }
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
                        map.as_ref().unwrap(), // map is guaranteed to be Some here
                        &player,
                        &players,
                        &mut active_projectiles,
                        &active_alerts,
                        Some(&font),
                    );
                }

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

                for proj in active_projectiles.iter() {
                    canvas.set_draw_color(proj.color);
                    let rect = Rect::new(
                        (offset_x as f32 + proj.x * cell_w) as i32,
                        (offset_y as f32 + proj.y * cell_h) as i32,
                        (cell_w as u32 / 2).max(1).try_into().unwrap(),
                        (cell_h as u32 / 2).max(1).try_into().unwrap(),
                    );
                    canvas.fill_rect(rect).ok();
                }
            }
        } else {
            // Game is not active (Game Over or You Win)
            canvas.set_draw_color(Color::RGB(0, 0, 0));
            canvas.clear();

            let (main_text, main_color) = if is_winner {
                ("YOU WIN!", Color::RGB(0, 255, 0))
            } else {
                ("GAME OVER!", Color::RGB(255, 0, 0))
            };

            // Pre-render main text texture if not already done
            let texture_to_use = if is_winner {
                if you_win_texture.is_none() {
                    let surface = font.render(main_text).blended(main_color).map_err(|e| e.to_string())?;
                    you_win_texture = Some(texture_creator.create_texture_from_surface(&surface).map_err(|e| e.to_string())?);
                }
                &you_win_texture
            } else {
                if game_over_texture.is_none() {
                    let surface = font.render(main_text).blended(main_color).map_err(|e| e.to_string())?;
                    game_over_texture = Some(texture_creator.create_texture_from_surface(&surface).map_err(|e| e.to_string())?);
                }
                &game_over_texture
            };
            
            if let Some(texture) = texture_to_use {
                let TextureQuery { width, height, .. } = texture.query();
                let main_rect = Rect::new(
                    (800 - width) as i32 / 2,
                    (600 - height) as i32 / 2 - 30,
                    width,
                    height,
                );
                canvas.copy(&texture, None, Some(main_rect)).ok();
            }

            // Pre-render exit message texture if not already done
            if exit_message_texture.is_none() {
                let exit_message = "Press esc to exit..";
                let exit_surface = font
                    .render(exit_message)
                    .blended(Color::RGB(200, 200, 200))
                    .map_err(|e| e.to_string())?;
                exit_message_texture = Some(texture_creator.create_texture_from_surface(&exit_surface).map_err(|e| e.to_string())?);
            }

            if let Some(texture) = &exit_message_texture {
                let TextureQuery {
                    width: exit_w,
                    height: exit_h,
                    ..
                } = texture.query();
                let exit_rect = Rect::new(
                    (800 - exit_w) as i32 / 2,
                    (600 - exit_h) as i32 / 2 + 30,
                    exit_w,
                    exit_h,
                );
                canvas.copy(&texture, None, Some(exit_rect)).ok();
            }
        }

        // --- FPS Calculation and Display ---
        frame_count += 1;
        let now = Instant::now();
        if now.duration_since(last_fps_time) >= Duration::from_secs(1) {
            fps = frame_count;
            frame_count = 0;
            last_fps_time = now;
            
            // Only update the FPS texture if the FPS value has changed
            if fps as i32 != last_displayed_fps {
                let fps_text = format!("FPS: {}", fps);
                let surface = font
                    .render(&fps_text)
                    .blended(Color::RGB(255, 0, 0))
                    .map_err(|e| e.to_string())?;
                fps_texture = Some(texture_creator
                    .create_texture_from_surface(&surface)
                    .map_err(|e| e.to_string())?);
                last_displayed_fps = fps as i32;
            }
        }

        // Draw FPS on screen if texture exists
        if let Some(texture) = &fps_texture {
            let TextureQuery { width, height, .. } = texture.query();
            let target = Rect::new(10, 10, width, height);
            canvas.copy(&texture, None, Some(target)).ok();
        }

        canvas.present();

        // --- Frame Rate Capping ---
        let frame_end_time = Instant::now();
        let elapsed_time = frame_end_time.duration_since(frame_start_time);
        if elapsed_time < FRAME_DURATION {
            std::thread::sleep(FRAME_DURATION - elapsed_time);
        }
    }

    Ok(())
}