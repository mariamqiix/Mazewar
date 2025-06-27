mod game;
use crossterm::event::{self, Event, KeyCode, KeyEvent};
use game::map::Map;
use game::player::*;

use sdl2::keyboard::Keycode;
use sdl2::pixels::Color;
use sdl2::rect::Rect;
use std::time::{Duration, Instant};
use std::f64::consts::PI;
use std::net::UdpSocket;
use std::io::{self, Write};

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
    let sdl_context = sdl2::init()?;
    let video_subsystem = sdl_context.video()?;
    let (socket, server_ip, username) = setup_connection();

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

    let mut last_frame = Instant::now();

    'running: loop {
        for event in event_pump.poll_iter() {
            match event {
                sdl2::event::Event::Quit { .. } => break 'running,
                sdl2::event::Event::KeyDown {
                    keycode: Some(key), ..
                } => match key {
                    Keycode::Up => player.move_player(Direction::Up, &map),
                    Keycode::Down => player.move_player(Direction::Down, &map),
                    Keycode::Left => player.move_player(Direction::Left, &map),
                    Keycode::Right => player.move_player(Direction::Right, &map),
                    Keycode::Escape => break 'running,
                    _ => {}
                },
                _ => {}
            }
        }

        canvas.set_draw_color(Color::RGB(255, 255, 255));
        canvas.clear();

        draw_3d_view(&mut canvas, &map, &player)?;
        draw_minimap(&mut canvas, &map, &player)?;

        let frame_time = Instant::now().duration_since(last_frame).as_secs_f32();
        let fps = if frame_time > 0.0 { 1.0 / frame_time } else { 0.0 };
        println!("FPS: {:.2}", fps);
        last_frame = Instant::now();

        canvas.present();
        ::std::thread::sleep(Duration::from_millis(16));
    }

    Ok(())
}

fn draw_minimap(
    canvas: &mut sdl2::render::Canvas<sdl2::video::Window>,
    map: &Map,
    player: &Player,
) -> Result<(), String> {
    let minimap_width = (map.width as u32) * MINIMAP_TILE_SIZE;
    let minimap_offset_x = ((WINDOW_WIDTH - minimap_width) / 2) as i32;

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

    canvas.set_draw_color(Color::RGB(255, 0, 0));
    let px = player.x as i32 * MINIMAP_TILE_SIZE as i32 + minimap_offset_x;
    let py = player.y as i32 * MINIMAP_TILE_SIZE as i32 + MINIMAP_OFFSET_Y;
    canvas.fill_rect(Rect::new(px, py, MINIMAP_TILE_SIZE, MINIMAP_TILE_SIZE))?;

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


// pub fn draw_3d_view(
//     canvas: &mut sdl2::render::Canvas<sdl2::video::Window>,
//     map: &Map,
//     player: &Player,
// ) -> Result<(), String> {
//     let screen_width = 800;
//     let screen_height = 400;
//     let fov = PI / 3.0;
//     let num_rays = screen_width;
//     let ray_angle_step = fov / num_rays as f64;

//     let px = player.x as f64 + 0.5;
//     let py = player.y as f64 + 0.5;
//     let dir_angle = match player.direction {
//         Direction::Up => 3.0 * PI / 2.0,
//         Direction::Down => PI / 2.0,
//         Direction::Left => PI,
//         Direction::Right => 0.0,
//     };

//     for ray in 0..num_rays {
//         let ray_angle = dir_angle - fov / 2.0 + ray as f64 * ray_angle_step;
//         let ray_dx = ray_angle.cos();
//         let ray_dy = ray_angle.sin();
//         let mut dist = 0.0;
//         let max_depth = 20.0;
//         let step_size = 0.01;
//         let mut rx = px;
//         let mut ry = py;
//         let mut hit = false;
//         let mut hit_x = 0;
//         let mut hit_y = 0;

//         while dist < max_depth {
//             rx = px + ray_dx * dist;
//             ry = py + ray_dy * dist;
//             let mx = rx as isize;
//             let my = ry as isize;

//             if mx < 0 || my < 0 || mx as usize >= map.width || my as usize >= map.height {
//                 break;
//             }

//             if map.grid[my as usize][mx as usize] == '#' {
//                 hit = true;
//                 hit_x = mx as usize;
//                 hit_y = my as usize;
//                 break;
//             }

//             dist += step_size;
//         }

//         if hit {
//             let corrected_dist = dist * (dir_angle - ray_angle).cos();
//             let wall_height = (screen_height as f64 * 0.75) / corrected_dist;
//             let wall_height = wall_height.min(screen_height as f64);
//             let wall_top = (screen_height as f64 / 2.0 - wall_height / 2.0) as i32;
//             let wall_bottom = (screen_height as f64 / 2.0 + wall_height / 2.0) as i32;

//             let cardinal = [(-1, 0), (1, 0), (0, -1), (0, 1)];
//             let diagonals = [(-1, -1), (-1, 1), (1, -1), (1, 1)];
//             let mut cardinal_count = 0;
//             let mut diagonal_empty = 0;

//             for (dx, dy) in cardinal.iter() {
//                 let nx = hit_x as isize + dx;
//                 let ny = hit_y as isize + dy;
//                 if nx >= 0 && ny >= 0 && (nx as usize) < map.width && (ny as usize) < map.height {
//                     if map.grid[ny as usize][nx as usize] == '#' {
//                         cardinal_count += 1;
//                     }
//                 }
//             }

//             for (dx, dy) in diagonals.iter() {
//                 let nx = hit_x as isize + dx;
//                 let ny = hit_y as isize + dy;
//                 if nx >= 0 && ny >= 0 && (nx as usize) < map.width && (ny as usize) < map.height {
//                     if map.grid[ny as usize][nx as usize] != '#' {
//                         diagonal_empty += 1;
//                     }
//                 }
//             }

//             let is_inner_corner = cardinal_count >= 2 && diagonal_empty >= 2;
//             let is_outer_corner = cardinal_count == 1 && diagonal_empty >= 2;
//             let is_edge = cardinal_count < 4;

//             let intensity = (1.0 - corrected_dist / max_depth).clamp(0.0, 1.0);
//             let shade = (200.0 * intensity) as u8;
//             let wall_color = Color::RGB(shade, shade, shade);

//             canvas.set_draw_color(wall_color);
//             canvas.fill_rect(Rect::new(ray as i32, wall_top, 1, wall_height as u32))?;

//             if is_inner_corner || is_outer_corner || is_edge {
//                 canvas.set_draw_color(Color::RGB(0, 0, 0));
//                 canvas.fill_rect(Rect::new(ray as i32, wall_top, 1, wall_height as u32))?;
//             }

//             if wall_top >= 1 {
//                 canvas.set_draw_color(Color::RGB(0, 0, 0));
//                 canvas.fill_rect(Rect::new(ray as i32, wall_top, 1, 1))?;
//             }
//             if wall_bottom < screen_height as i32 - 1 {
//                 canvas.set_draw_color(Color::RGB(0, 0, 0));
//                 canvas.fill_rect(Rect::new(ray as i32, wall_bottom - 1, 1, 1))?;
//             }
//         }
//     }

//     Ok(())
// }

// pub fn draw_3d_view(
//     canvas: &mut sdl2::render::Canvas<sdl2::video::Window>,
//     map: &Map,
//     player: &Player,
// ) -> Result<(), String> {
//     let screen_width = 800;
//     let screen_height = 400;
//     let fov = PI / 3.0;
//     let num_rays = screen_width;
//     let ray_angle_step = fov / num_rays as f64;

//     let px = player.x as f64 + 0.5;
//     let py = player.y as f64 + 0.5;
//     let dir_angle = match player.direction {
//         Direction::Up => 3.0 * PI / 2.0,
//         Direction::Down => PI / 2.0,
//         Direction::Left => PI,
//         Direction::Right => 0.0,
//     };

//     for ray in 0..num_rays {
//         let ray_angle = dir_angle - fov / 2.0 + ray as f64 * ray_angle_step;
//         let ray_dx = ray_angle.cos() * 0.05;
//         let ray_dy = ray_angle.sin() * 0.05;
//         let mut dist = 0.0;
//         let max_depth = 20.0;

//         let mut hit = false;
//         let mut rx = px;
//         let mut ry = py;
//         let mut hit_x = 0;
//         let mut hit_y = 0;

//         while !hit && dist < max_depth {
//             rx += ray_dx;
//             ry += ray_dy;
//             dist += 0.05;

//             let mx = rx as usize;
//             let my = ry as usize;

//             if mx >= map.width || my >= map.height {
//                 break;
//             }

//             if map.grid[my][mx] == '#' {
//                 hit = true;
//                 hit_x = mx;
//                 hit_y = my;
//             }
//         }

//         if hit {
//             let corrected_dist = dist * (dir_angle - ray_angle).cos();
//             let wall_height = (screen_height as f64 * 0.75) / corrected_dist;
//             let wall_height = wall_height.min(screen_height as f64);

//             let wall_top = (screen_height as f64 / 2.0 - wall_height / 2.0) as i32;
//             let wall_bottom = (screen_height as f64 / 2.0 + wall_height / 2.0) as i32;

//             let mut is_corner = false;
//             let neighbors = [(-1, 0), (1, 0), (0, -1), (0, 1)];
//             let mut wall_count = 0;
//             for (dx, dy) in neighbors.iter() {
//                 let nx = hit_x as isize + dx;
//                 let ny = hit_y as isize + dy;
//                 if nx >= 0 && ny >= 0 && (nx as usize) < map.width && (ny as usize) < map.height {
//                     if map.grid[ny as usize][nx as usize] == '#' {
//                         wall_count += 1;
//                     }
//                 }
//             }
//             if wall_count <= 2 {
//                 is_corner = true;
//             }

//             let base_color = if is_corner {
//                 Color::RGB(255, 255, 255)
//             } else {
//                 Color::RGB(0, 0, 0)
//             };

//             canvas.set_draw_color(base_color);
//             let wall_rect = Rect::new(ray as i32, wall_top, 1, wall_height as u32);
//             canvas.fill_rect(wall_rect)?;

//             canvas.set_draw_color(Color::RGB(0, 0, 0));
//             if wall_top >= 1 {
//                 canvas.fill_rect(Rect::new(ray as i32, wall_top, 1, 2))?;
//             }
//             if wall_bottom < screen_height as i32 - 1 {
//                 canvas.fill_rect(Rect::new(ray as i32, wall_bottom - 2, 1, 2))?;
//             }

//             if is_corner {
//                 canvas.set_draw_color(Color::RGB(0, 0, 0));
//                 canvas.fill_rect(Rect::new(ray as i32, wall_top + 2, 1, 3))?;
//             }
//         }
//     }

//     Ok(())
// }