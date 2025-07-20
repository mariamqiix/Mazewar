use std::io::{self, Write};
use std::net::SocketAddr;
use std::time::{Duration, Instant};

use sdl2::event::Event;
use sdl2::keyboard::Keycode;
use sdl2::pixels::Color;
use sdl2::rect::Rect;
use sdl2::render::TextureQuery;

use crate::game::map::GameMap;
use crate::game::player::Player;
use crate::game::projectile::Projectile;
use crate::game::raycaster::{
    Alert, AlertType, create_alert, raycast_for_projectile_range, render_scene_with_alerts,
};

pub fn parse_server_message(msg: &str, _: &str) -> Option<(GameMap, Vec<Player>)> {
    let mut width = 0;
    let mut height = 0;
    let mut grid: Vec<String> = Vec::new();
    let mut players: Vec<Player> = Vec::new();

    for line in msg.lines() {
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
            for entry in data.split(':') {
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
                        is_shooting: false, // This will be set by client input
                    });
                }
            }
        } else if let Some(data) = line.strip_prefix("Spawn:") {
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
                        is_shooting: false, // This will be set by client input
                    });
                }
            }
        }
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
pub fn parse_player_entry(entry: &str) -> Option<Player> {
    let trimmed = if let Some(rest) = entry.strip_prefix("Update:") {
        rest
    } else if let Some(rest) = entry.strip_prefix("Spawn:") {
        rest
    } else {
        return None; // Neither Update: nor Spawn:
    };

    let parts: Vec<&str> = trimmed.split(',').collect();

    if parts.len() >= 5 {
        let name = parts[0].trim().to_string();
        let x = parts[1].parse().ok()?;
        let y = parts[2].parse().ok()?;
        let rotation = parts[3].parse().ok()?;
        let health = parts[4].parse().ok()?;

        Some(Player {
            name,
            x,
            y,
            rotation,
            health,
            alive: true,
            is_shooting: false,
        })
    } else {
        None
    }
}

pub fn parse_maze_only(msg: &str) -> Option<GameMap> {
    let mut width = 0;
    let mut height = 0;
    let mut grid: Vec<String> = Vec::new();

    for line in msg.lines() {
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
        }
    }

    Some(GameMap {
        width,
        height,
        grid,
    })
}

pub fn get_valid_ip() -> String {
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

pub fn get_valid_username() -> String {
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

pub fn get_difficulty() -> u8 {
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

pub fn receive_data(
    socket: &std::net::UdpSocket,
    map: &mut Option<GameMap>,
    players: &mut Vec<Player>,
    active_projectiles: &mut Vec<Projectile>,
    active_alerts: &mut Vec<Alert>,
    username: &str,
    game_active: &mut bool,
    killed: &mut bool,
    is_winner: &mut bool,
) {
    let mut buf = [0u8; 4096];
    if let Ok(size) = socket.recv(&mut buf) {
        let msg = String::from_utf8_lossy(&buf[..size]);
        if msg.starts_with("Maze:") {
            let parsed = parse_maze_only(&msg);
            if let Some(new_map) = parsed {
                if !new_map.grid.is_empty() {
                    *map = Some(new_map);
                }
            }
        } else if msg.starts_with("Update:") || msg.starts_with("Spawn:") {
            let parsed = parse_player_entry(&msg);
            if let Some(player) = parsed {
                if let Some(existing_player) = players.iter_mut().find(|p| p.name == player.name) {
                    existing_player.update_info(player.x, player.y, player.rotation, player.health);
                } else {
                    players.push(player);
                }
            }
            for p in players {
                println!(
                    "Player: {}, Position: ({:.2}, {:.2}), Rotation: {:.2}, Health: {}",
                    p.name, p.x, p.y, p.rotation, p.health
                );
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
                for p in players {
                    if p.name == owner_name {
                        p.is_shooting = true;
                    }
                }

                let projectile =
                    Projectile::new(start_x, start_y, dir_x, dir_y, max_range, color, owner_name);
                active_projectiles.push(projectile);
            }
        } else if msg.starts_with("YouWereHit:") {
            active_alerts.push(create_alert("You got a hit!", AlertType::Info));
        } else if let Some(elim_data) = msg.strip_prefix("Eliminated:") {
            let eliminated_player_name = elim_data.trim().to_string();
            println!("Player '{}' was eliminated!", eliminated_player_name);

            players.retain(|p| p.name != eliminated_player_name);
            println!(
                "Remaining players: {:?}",
                players.iter().map(|p| &p.name).collect::<Vec<&String>>()
            );

            active_alerts.push(create_alert(
                &format!("{} has been eliminated!", eliminated_player_name),
                AlertType::Warning,
            ));

            if eliminated_player_name == username {
                *game_active = false;
                println!("You were eliminated! Game Over.");
                *killed = true;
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
            *is_winner = true;
            *game_active = false;
        } else {
            let parsed = parse_server_message(&msg, &username);
            if let Some((new_map, new_players)) = parsed {
                if !new_map.grid.is_empty() {
                    *map = Some(new_map);
                }
                *players = new_players;
            }
        }
    }
}

pub fn input_handling(
    event_pump: &mut sdl2::EventPump,
    socket: &std::net::UdpSocket,
    map: &Option<GameMap>,
    players: &mut Vec<Player>,
    active_projectiles: &mut Vec<Projectile>,
    username: &str,
    game_active: bool,
    keys_pressed: &mut std::collections::HashSet<Keycode>,
) -> bool {
    // --- Input Handling ---
    for event in event_pump.poll_iter() {
        match event {
            Event::Quit { .. } => {
                let _ = socket.send(b"Exit");
                return false;
            }
            Event::KeyDown {
                keycode: Some(key),
                repeat,
                ..
            } => {
                if key == Keycode::Escape {
                    let _ = socket.send(b"Exit");
                    return false;
                }
                if game_active {
                    match key {
                        Keycode::W | Keycode::A | Keycode::S | Keycode::D => {
                            keys_pressed.insert(key);
                        }
                        Keycode::Q | Keycode::E => {
                            keys_pressed.insert(key);
                        }
                        Keycode::Space if !repeat => {
                            if let Some( current_map) = map {
                                let player_data_for_raycast =
                                    players.iter().find(|p| p.name == username).map(|p| {
                                        (
                                            p.x as f32 + 0.5,
                                            p.y as f32 + 0.5,
                                            p.rotation.cos(),
                                            p.rotation.sin(),
                                            p.name.clone(),
                                            p.is_shooting,
                                        )
                                    });

                                if let Some((
                                    px,
                                    py,
                                    fire_dir_x,
                                    fire_dir_y,
                                    player_name_clone,
                                    player_already_shooting,
                                )) = player_data_for_raycast
                                {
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
                                        println!("{}", max_projectile_range);
                                        let start_x = px + fire_dir_x * spawn_offset;
                                        let start_y = py + fire_dir_y * spawn_offset;

                                        let new_projectile = Projectile::new(
                                            start_x,
                                            start_y,
                                            fire_dir_x,
                                            fire_dir_y,
                                            max_projectile_range,
                                            Color::RGB(255, 165, 0),
                                            username.clone().to_string(),
                                        );
                                        active_projectiles.push(new_projectile);

                                        if let Some(current_player) =
                                            players.iter_mut().find(|p| p.name == username)
                                        {
                                            current_player.is_shooting = true;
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
                            if let Some(player_idx) =
                                players.iter().position(|p| p.name == username)
                            {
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
    return true;
}

pub fn canvas_Engine(
    canvas: &mut sdl2::render::Canvas<sdl2::video::Window>,
    texture_creator: &sdl2::render::TextureCreator<sdl2::video::WindowContext>,
    font: &sdl2::ttf::Font,
    map: &Option<GameMap>,
    players: &Vec<Player>,
    active_projectiles: &mut Vec<Projectile>,
    active_alerts: &mut Vec<Alert>,
    username: &str,
    game_active: bool,
    is_winner: &bool,
    delta_time: f32,
    frame_count: &mut u32,
    fps: &mut u32,
    last_fps_time: &mut Instant,
) {
    if game_active {
        if let Some(m) = map {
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
        if let Some(m) = map {
            if let Some(player) = players
                .iter()
                .find(|p| p.name.trim().eq_ignore_ascii_case(&username))
            {
                render_scene_with_alerts(
                    canvas,
                    map.as_ref().unwrap(),
                    &player,
                    &players,
                    active_projectiles,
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
        canvas.set_draw_color(Color::RGB(0, 0, 0));
        canvas.clear();

        let (main_text, main_color) = if *is_winner {
            ("YOU WIN!", Color::RGB(0, 255, 0))
        } else {
            ("GAME OVER!", Color::RGB(255, 0, 0))
        };

        let main_surface = font
            .render(main_text)
            .blended(main_color)
            .map_err(|e| e.to_string())
            .unwrap();
        let main_texture = texture_creator
            .create_texture_from_surface(&main_surface)
            .map_err(|e| e.to_string())
            .unwrap();
        let TextureQuery { width, height, .. } = main_texture.query();
        let main_rect = Rect::new(
            (800 - width) as i32 / 2,
            (600 - height) as i32 / 2 - 30,
            width,
            height,
        );
        canvas.copy(&main_texture, None, Some(main_rect)).ok();

        let exit_message = "Press esc to exit..";
        let exit_surface = font
            .render(exit_message)
            .blended(Color::RGB(200, 200, 200))
            .map_err(|e| e.to_string())
            .unwrap();
        let exit_texture = texture_creator
            .create_texture_from_surface(&exit_surface)
            .map_err(|e| e.to_string())
            .unwrap();
        let TextureQuery {
            width: exit_w,
            height: exit_h,
            ..
        } = exit_texture.query();
        let exit_rect = Rect::new(
            (800 - exit_w) as i32 / 2,
            (600 - exit_h) as i32 / 2 + 30,
            exit_w,
            exit_h,
        );
        canvas.copy(&exit_texture, None, Some(exit_rect)).ok();
    }

    // --- FPS Calculation ---
    *frame_count += 1;
    let now = Instant::now();
    if now.duration_since(*last_fps_time) >= Duration::from_secs(1) {
        *fps = *frame_count;
        *frame_count = 0;
        *last_fps_time = now;
    }

    // Draw FPS on screen
    let fps_text = format!("FPS: {}", fps);
    let surface = font
        .render(&fps_text)
        .blended(Color::RGB(255, 0, 0))
        .map_err(|e| e.to_string())
        .unwrap();
    let texture = texture_creator
        .create_texture_from_surface(&surface)
        .map_err(|e| e.to_string())
        .unwrap();
    let TextureQuery { width, height, .. } = texture.query();
    let target = Rect::new(10, 10, width, height);
    canvas.copy(&texture, None, Some(target)).ok();

    canvas.present();
}
