mod game;
use crossterm::event::{self, Event, KeyCode, KeyEvent};
use game::map::Map;
use game::player::*;

use sdl2::keyboard::Keycode;
use sdl2::pixels::Color;
use sdl2::rect::Rect;
use sdl2::render::Canvas;
use sdl2::video::Window;

use std::time::{Duration, Instant};
use std::f64::consts::PI;
use std::net::UdpSocket;
use std::io::{self, Write};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::thread;

use crate::game::player::Player;

extern crate sdl2;
const WINDOW_WIDTH: u32 = 600;

const VIEWPORT_WIDTH: u32 = 600;
const VIEWPORT_HEIGHT: u32 = 400;
const VIEWPORT_OFFSET_Y: i32 = 20;

const MINIMAP_TILE_SIZE: u32 = 8;
const VERTICAL_SPACING: u32 = 20; // space between 3D view and minimap
const MINIMAP_OFFSET_Y: i32 = VIEWPORT_OFFSET_Y + VIEWPORT_HEIGHT as i32 + VERTICAL_SPACING as i32;

pub fn poll_input_event() -> Option<Direction> {
    if event::poll(Duration::from_millis(100)).unwrap() {
        if let Event::Key(KeyEvent { code, .. }) = event::read().unwrap() {
            match code {
                KeyCode::Up => return Some(Direction::Up),
                KeyCode::Down => return Some(Direction::Down),
                KeyCode::Left => return Some(Direction::Left),
                KeyCode::Right => return Some(Direction::Right),
                _ => {}
            }
        }
    }
    None
}

fn main() -> Result<(), String> {
    let (socket, server_ip, username) = setup_connection();
    let socket_clone = socket.try_clone().unwrap();
    let username_clone = username.clone(); 
    let all_players = Arc::new(Mutex::new(HashMap::<String, Player>::new()));
    let players_clone = Arc::clone(&all_players);

    thread::spawn(move || {
        let mut buf = [0u8; 1024];
        loop {
            if let Ok((amt, _)) = socket_clone.recv_from(&mut buf) {
                let msg = String::from_utf8_lossy(&buf[..amt]);
                if msg.starts_with("Update:") {
                    let data = msg.trim_start_matches("Update:");
                    let mut players = players_clone.lock().unwrap();
                    for entry in data.split('|') {
                        let parts: Vec<&str> = entry.split(',').collect();
                        if parts.len() == 4 {
                            let name = parts[0].to_string();
                            if name == username_clone {
                                continue;
                            }
                            let x = parts[1].parse().unwrap_or(0.0);
                            let y = parts[2].parse().unwrap_or(0.0);
                            let direction = parts[3].parse().unwrap_or(0.0);
                            players.insert(name.clone(), Player::from_network(name, x, y, direction));
                        }
                    }
                } else if msg.starts_with("Hit:") {
                    println!("{} was hit!", msg.trim_start_matches("Hit:"));
                }
            }
        }
    });


    let sdl_context = sdl2::init()?;
    let video_subsystem = sdl_context.video()?;
    let window = video_subsystem
        .window("Maze Warz", 600, 800)
        .position_centered()
        .build()
        .map_err(|e| e.to_string())?;

    let mut canvas = window
        .into_canvas()
        .present_vsync()
        .build()
        .map_err(|e| e.to_string())?;

    let mut event_pump = sdl_context.event_pump()?;

    let map = Map::generate();
    let mut player = Player::new("Alice", "192.168.1.42", &map);
    all_players.lock().unwrap().insert(username.clone(), player.clone());

    let mut last_frame = Instant::now();

    'running: loop {
        for event in event_pump.poll_iter() {
            match event {
                sdl2::event::Event::Quit { .. } => break 'running,
                sdl2::event::Event::KeyDown {
                    keycode: Some(key), ..
                } => match key {
                    Keycode::Up => { socket.send_to(b"Move:UP", &server_ip).ok(); },
                    Keycode::Down => { socket.send_to(b"Move:DOWN", &server_ip).ok(); },
                    Keycode::Left => { socket.send_to(b"Move:LEFT", &server_ip).ok(); },
                    Keycode::Right => { socket.send_to(b"Move:RIGHT", &server_ip).ok(); },
                    Keycode::A => { socket.send_to(b"Rotate:LEFT", &server_ip).ok(); },
                    Keycode::D => { socket.send_to(b"Rotate:RIGHT", &server_ip).ok(); },
                    Keycode::Space => { socket.send_to(b"Shoot", &server_ip).ok(); },
                    Keycode::Escape => break 'running,
                    _ => {}
                }
                _ => {},
            }
        }

        canvas.set_draw_color(Color::RGB(255, 255, 255));
        canvas.clear();

        draw_3d_view(&mut canvas, &map, &player)?;
        let players = all_players.lock().unwrap();
        draw_minimap(&mut canvas, &map, &players)?;

        //draw_minimap(&mut canvas, &map, &player)?;

        let frame_time = Instant::now().duration_since(last_frame).as_secs_f32();
        let fps = if frame_time > 0.0 { 1.0 / frame_time } else { 0.0 };
        //println!("FPS: {:.2}", fps);
        last_frame = Instant::now();

        canvas.present();
        ::std::thread::sleep(Duration::from_millis(16));
    }

    Ok(())
}

pub fn draw_minimap(
    canvas: &mut Canvas<Window>,
    map: &Map,
    players: &HashMap<String, Player>,
) -> Result<(), String> {
    let minimap_width = (map.width as u32) * MINIMAP_TILE_SIZE;
    let minimap_offset_x = ((WINDOW_WIDTH - minimap_width) / 2) as i32;

    // Draw maze tiles
    for (y, row) in map.grid.iter().enumerate() {
        for (x, &cell) in row.iter().enumerate() {
            let color = match cell {
                ' ' => Color::RGB(100, 100, 100),
                _ => Color::RGB(200, 200, 200),
            };
            canvas.set_draw_color(color);
            let rect = Rect::new(
                x as i32 * MINIMAP_TILE_SIZE as i32 + minimap_offset_x,
                y as i32 * MINIMAP_TILE_SIZE as i32 + MINIMAP_OFFSET_Y,
                MINIMAP_TILE_SIZE,
                MINIMAP_TILE_SIZE,
            );
            canvas.fill_rect(rect)?;
        }
    }

    // Draw all players as blue squares
    for player in players.values() {
        canvas.set_draw_color(Color::RGB(0, 0, 255));
        let px = player.x as i32 * MINIMAP_TILE_SIZE as i32 + minimap_offset_x;
        let py = player.y as i32 * MINIMAP_TILE_SIZE as i32 + MINIMAP_OFFSET_Y;
        canvas.fill_rect(Rect::new(px, py, MINIMAP_TILE_SIZE, MINIMAP_TILE_SIZE))?;
    }

    Ok(())
}

pub fn draw_3d_view(
    canvas: &mut sdl2::render::Canvas<sdl2::video::Window>,
    map: &Map,
    player: &Player,
) -> Result<(), String> {
    let fov = PI / 3.0;
    let num_rays = VIEWPORT_WIDTH;
    let ray_angle_step = fov / num_rays as f64;

    let px = player.x as f64 + 0.5;
    let py = player.y as f64 + 0.5;
    let dir_angle = match player.direction {
        Direction::Up => 3.0 * PI / 2.0,
        Direction::Down => PI / 2.0,
        Direction::Left => PI,
        Direction::Right => 0.0,
    };

    for ray in 0..num_rays {
        let ray_angle = dir_angle - fov / 2.0 + ray as f64 * ray_angle_step;
        let ray_dx = ray_angle.cos();
        let ray_dy = ray_angle.sin();
        let mut dist = 0.0;
        let max_depth = 20.0;
        let step_size = 0.01;
        let mut rx = px;
        let mut ry = py;
        let mut hit = false;
        let mut hit_x = 0;
        let mut hit_y = 0;

        while dist < max_depth {
            rx = px + ray_dx * dist;
            ry = py + ray_dy * dist;
            let mx = rx as isize;
            let my = ry as isize;
            if mx < 0 || my < 0 || mx as usize >= map.width || my as usize >= map.height {
                break;
            }
            if map.grid[my as usize][mx as usize] == '#' {
                hit = true;
                hit_x = mx as usize;
                hit_y = my as usize;
                break;
            }
            dist += step_size;
        }

        if hit {
            let corrected_dist = dist * (dir_angle - ray_angle).cos();
            let wall_height = (VIEWPORT_HEIGHT as f64 * 0.75) / corrected_dist;
            let wall_height = wall_height.min(VIEWPORT_HEIGHT as f64);
            let wall_top = (VIEWPORT_HEIGHT as f64 / 2.0 - wall_height / 2.0) as i32;
            let wall_bottom = (VIEWPORT_HEIGHT as f64 / 2.0 + wall_height / 2.0) as i32;

            let mut is_corner = false;
            let neighbors = [(-1, 0), (1, 0), (0, -1), (0, 1)];
            let mut wall_count = 0;
            for (dx, dy) in neighbors.iter() {
                let nx = hit_x as isize + dx;
                let ny = hit_y as isize + dy;
                if nx >= 0 && ny >= 0 && (nx as usize) < map.width && (ny as usize) < map.height {
                    if map.grid[ny as usize][nx as usize] == '#' {
                        wall_count += 1;
                    }
                }
            }
            if wall_count <= 2 {
                is_corner = true;
            }

            let intensity = (1.0 - corrected_dist / max_depth).clamp(0.0, 1.0);
            let shade = (215.0 * intensity) as u8;
            let base_color = Color::RGB(shade, shade, shade);

            canvas.set_draw_color(base_color);
            let wall_rect = Rect::new(ray as i32, wall_top, 1, wall_height as u32);
            canvas.fill_rect(wall_rect)?;

            canvas.set_draw_color(Color::RGB(0, 0, 0));
            if wall_top >= 1 {
                canvas.draw_point(sdl2::rect::Point::new(ray as i32, wall_top))?;
            }
            if wall_bottom < VIEWPORT_HEIGHT as i32 - 1 {
                canvas.draw_point(sdl2::rect::Point::new(ray as i32, wall_bottom))?;
            }

            if is_corner {
                canvas.set_draw_color(Color::RGB(0, 0, 0));
                canvas.draw_point(sdl2::rect::Point::new(ray as i32, wall_top + 2))?;
                canvas.draw_point(sdl2::rect::Point::new(ray as i32, wall_bottom - 2))?;
            }
        }
    }

    Ok(())
}

fn prompt_for_input(prompt: &str) -> String {
    print!("{}", prompt);
    io::stdout().flush().unwrap();
    let mut input = String::new();
    io::stdin().read_line(&mut input).unwrap();
    input.trim().to_string()
}

fn setup_connection() -> (UdpSocket, String, String) {
    let server_ip = prompt_for_input("Enter IP Address (e.g., 127.0.0.1:34254): ");
    let username = prompt_for_input("Enter Username: ");

    let socket = UdpSocket::bind("0.0.0.0:0").expect("Couldn't bind to local socket");
    socket
        .send_to(format!("Join:{}", username).as_bytes(), &server_ip)
        .expect("Failed to send join message");

    println!("Sent join request to server at {}", server_ip);
    (socket, server_ip, username)
}
