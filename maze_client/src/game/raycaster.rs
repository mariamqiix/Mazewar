use sdl2::pixels::Color;
use sdl2::rect::Rect;
use sdl2::render::Canvas;
use sdl2::video::Window;
//use sdl2::ttf::{Font, Sdl2TtfContext}; 
use sdl2::ttf::Font; 

use crate::game::map::GameMap;
use crate::game::player::Player;
use crate::game::projectile::Projectile;

// Add this struct to hold alert information
#[allow(dead_code)]
pub struct Alert {
    pub message: String,
    pub duration: f32, // Duration in seconds
    pub remaining_time: f32,
    pub color: Color,
}

impl Alert {
    pub fn new(message: String, duration: f32, color: Color) -> Self {
        Alert {
            message,
            duration,
            remaining_time: duration,
            color,
        }
    }

    pub fn update(&mut self, delta_time: f32) -> bool {
        self.remaining_time -= delta_time;
        self.remaining_time > 0.0
    }
}

// Function to render text alert on screen
pub fn render_alert(
    canvas: &mut Canvas<Window>,
    font: &Font,
    alert: &Alert,
) -> Result<(), Box<dyn std::error::Error>> {
    let (screen_w, screen_h) = canvas.output_size()?;
    
    // Create text surface
    let surface = font.render(&alert.message)
        .blended(alert.color)?;
    
    // Create texture from surface
    let texture_creator = canvas.texture_creator();
    let texture = texture_creator.create_texture_from_surface(&surface)?;
    
    // Get text dimensions
    let text_width = surface.width();
    let text_height = surface.height();
    
    // Calculate position (centered horizontally, upper third of screen)
    let x = (screen_w - text_width) / 2;
    let y = screen_h / 6;
    
    // Create semi-transparent background
    let padding = 20;
    let bg_rect = Rect::new(
        x as i32 - padding,
        y as i32 - padding,
        text_width + (padding * 2) as u32,
        text_height + (padding * 2) as u32,
    );
    
    // Draw background with transparency effect
    canvas.set_draw_color(Color::RGBA(0, 0, 0, 180));
    canvas.fill_rect(bg_rect)?;
    
    // Draw border
    canvas.set_draw_color(Color::RGBA(255, 255, 255, 200));
    canvas.draw_rect(bg_rect)?;
    
    // Draw the text
    let text_rect = Rect::new(x as i32, y as i32, text_width, text_height);
    canvas.copy(&texture, None, text_rect)?;
    
    Ok(())
}

// Enhanced render_scene function with alert support
pub fn render_scene_with_alerts(
    canvas: &mut Canvas<Window>,
    map: &GameMap,
    player: &Player,
    players: &[Player],
    active_projectiles: &mut Vec<Projectile>,
    alerts: &[Alert],
    font: Option<&Font>, // Optional font for alerts
) {
    // First render the normal scene
    render_scene(canvas, map, player, players, active_projectiles);
    
    // Then render alerts on top
    if let Some(font) = font {
        for alert in alerts {
            if let Err(e) = render_alert(canvas, font, alert) {
                eprintln!("Failed to render alert: {}", e);
            }
        }
    }
}

// Convenience function to create common alert types
pub fn create_alert(message: &str, alert_type: AlertType) -> Alert {
    match alert_type {
        AlertType::Info => Alert::new(
            message.to_string(),
            3.0,
            Color::RGB(255, 255, 255),
        ),
        AlertType::Warning => Alert::new(
            message.to_string(),
            4.0,
            Color::RGB(255, 255, 0),
        ),
        AlertType::Error => Alert::new(
            message.to_string(),
            5.0,
            Color::RGB(255, 100, 100),
        ),
        AlertType::Success => Alert::new(
            message.to_string(),
            3.0,
            Color::RGB(100, 255, 100),
        ),
    }
}

#[allow(dead_code)]
pub enum AlertType {
    Info,
    Warning,
    Error,
    Success,
}

#[allow(dead_code)]
// Enum to categorize different types of renderable sprites
enum RenderableSprite<'a> {
    Player(&'a Player),
    Projectile(&'a Projectile),
}

// Struct to hold pre-calculated information for rendering each sprite
struct SpriteRenderInfo<'a> {
    distance: f32,
    screen_x: i32,
    sprite_height: u32,
    sprite_width: u32,
    sprite_type: RenderableSprite<'a>,
    original_color: Color, // Store original color for shading
}

pub fn render_scene(
    canvas: &mut Canvas<Window>,
    map: &GameMap,
    player: &Player,
    players: &[Player],
    active_projectiles: &mut Vec<Projectile>,
) {
    let (screen_w, screen_h) = canvas.output_size().expect("Failed to get canvas output size");

    let max_render_depth = 20.0;
    // Initialize with a value indicating nothing drawn yet, or a very far distance.
    let mut depth_buffer = vec![max_render_depth + 1.0; screen_w as usize];

    let fov: f32 = std::f32::consts::FRAC_PI_2;
    let num_rays = screen_w as usize;
    let angle_step = fov / num_rays as f32;

    let px = player.x as f32 + 0.5;
    let py = player.y as f32 + 0.5;
    let pa = player.rotation;

    let half_screen_h = screen_h / 2;

    // --- Wall Raycasting ---
    for ray in 0..num_rays {
        let ray_angle: f32 = pa - fov / 2.0 + ray as f32 * angle_step;
        let ray_dir_x = ray_angle.cos();
        let ray_dir_y = ray_angle.sin();

        let mut dist = 0.0;
        let step_size = 0.02;

        while dist < max_render_depth {
            let test_x = (px + ray_dir_x * dist).floor() as i32;
            let test_y = (py + ray_dir_y * dist).floor() as i32;

            if test_x < 0 || test_y < 0 || test_x >= map.width as i32 || test_y >= map.height as i32 {
                break; // Out of map bounds
            }

            if map.is_wall(test_x as usize, test_y as usize) {
                let mut angle_diff = ray_angle - pa;
                while angle_diff > std::f32::consts::PI { angle_diff -= 2.0 * std::f32::consts::PI; }
                while angle_diff < -std::f32::consts::PI { angle_diff += 2.0 * std::f32::consts::PI; }

                let corrected_dist = (dist * angle_diff.cos()).max(0.0001);
                let wall_height = (screen_h as f32 / corrected_dist).round() as u32;

                let shade = ((255.0 / (1.0 + corrected_dist * corrected_dist * 0.1)).min(255.0)) as u8;

                // Draw Wall
                canvas.set_draw_color(Color::RGB(shade, shade, shade));
                let wall_rect_y = half_screen_h.saturating_sub(wall_height / 2) as i32;
                let wall_rect_h = wall_height.try_into().unwrap();
                let _ = canvas.fill_rect(Rect::new(
                    ray as i32,
                    wall_rect_y,
                    1,
                    wall_rect_h,
                ));

                // Draw Ceiling
                canvas.set_draw_color(Color::RGB(30, 30, 30));
                let _ = canvas.fill_rect(Rect::new(
                    ray as i32,
                    0,
                    1,
                    wall_rect_y.try_into().unwrap(), // Height up to the wall's top
                ));

                // Draw Floor
                canvas.set_draw_color(Color::RGB(50, 50, 50));
                let _ = canvas.fill_rect(Rect::new(
                    ray as i32,
                    (half_screen_h + wall_height / 2) as i32,
                    1,
                    screen_h.saturating_sub(half_screen_h + wall_height / 2).try_into().unwrap(),
                ));

                depth_buffer[ray as usize] = corrected_dist;
                break;
            }

            dist += step_size;
        }
    }

    // --- Collect and Sort Sprites (Players and Projectiles) ---
    let mut sprites_to_render: Vec<SpriteRenderInfo> = Vec::new();
    let sprite_scale = 0.5; // Adjust this value to make sprites smaller (e.g., 0.5 for half the size)

    // Add other players to the list of sprites to render
    for p in players {
        if p.name == player.name {
            continue;
        }

        let dx = p.x as f32 + 0.5 - px;
        let dy = p.y as f32 + 0.5 - py;
        let distance = (dx * dx + dy * dy).sqrt();

        let angle_to_player = dy.atan2(dx);
        let mut angle_diff = angle_to_player - pa;

        while angle_diff > std::f32::consts::PI { angle_diff -= 2.0 * std::f32::consts::PI; }
        while angle_diff < -std::f32::consts::PI { angle_diff += 2.0 * std::f32::consts::PI; }

        if angle_diff.abs() > fov / 2.0 || distance > max_render_depth {
            continue;
        }

        let corrected_dist = (distance * angle_diff.cos()).max(0.0001);
        let sprite_height = (screen_h as f32 / corrected_dist * sprite_scale).round() as u32;
        let sprite_width = sprite_height; // Player sprites are square

        let screen_x_center = (angle_diff + fov / 2.0) / fov * screen_w as f32;
        let screen_x = (screen_x_center - (sprite_width as f32 / 2.0)).round() as i32;

        sprites_to_render.push(SpriteRenderInfo {
            distance: corrected_dist,
            screen_x,
            sprite_height,
            sprite_width,
            sprite_type: RenderableSprite::Player(p),
            original_color: Color::RGB(255, 0, 0), // Base color for player eyes
        });
    }

    // Add projectiles to the list of sprites to render
    for proj in active_projectiles.iter() {
        let dx = proj.x - px;
        let dy = proj.y - py;
        let distance = (dx * dx + dy * dy).sqrt();

        let angle_to_projectile = dy.atan2(dx);
        let mut angle_diff = angle_to_projectile - pa;

        while angle_diff > std::f32::consts::PI { angle_diff -= 2.0 * std::f32::consts::PI; }
        while angle_diff < -std::f32::consts::PI { angle_diff += 2.0 * std::f32::consts::PI; }

        if angle_diff.abs() > fov / 2.0 || distance > max_render_depth {
            continue;
        }

        let corrected_dist = (distance * angle_diff.cos()).max(0.0001);
        let sprite_height = (screen_h as f32 / corrected_dist / 4.0 * sprite_scale).round() as u32;
        let sprite_width = sprite_height;

        let screen_x_center = (angle_diff + fov / 2.0) / fov * screen_w as f32;
        let screen_x = (screen_x_center - (sprite_width as f32 / 2.0)).round() as i32;

        sprites_to_render.push(SpriteRenderInfo {
            distance: corrected_dist,
            screen_x,
            sprite_height,
            sprite_width,
            sprite_type: RenderableSprite::Projectile(proj),
            original_color: proj.color, // Use projectile's defined color
        });
    }

    // Sort sprites from farthest to nearest. This is crucial for correct rendering
    sprites_to_render.sort_by(|a, b| b.distance.partial_cmp(&a.distance).unwrap());

    // --- Draw Sorted Sprites ---
    for sprite_info in sprites_to_render {
        let eye_radius = (sprite_info.sprite_width as f32 / 2.0).max(1.0);

        // Calculate shading based on distance, using original color for blending
        let shade_factor = (1.0 / (1.0 + sprite_info.distance * sprite_info.distance * 0.1)).min(1.0);
        let shaded_r = (sprite_info.original_color.r as f32 * shade_factor).round() as u8;
        let shaded_g = (sprite_info.original_color.g as f32 * shade_factor).round() as u8;
        let shaded_b = (sprite_info.original_color.b as f32 * shade_factor).round() as u8;

        // Calculate the top Y position for the sprite, aligning its *center* with the horizon.
        let sprite_center_y = half_screen_h as i32;
        let sprite_top_y = sprite_center_y - (sprite_info.sprite_height / 2) as i32;

        // Determine the horizontal drawing range for the sprite
        let draw_start_x = sprite_info.screen_x.max(0);
        let draw_end_x = (sprite_info.screen_x + sprite_info.sprite_width as i32).min(screen_w as i32);

        // Iterate through each vertical column of the sprite
        for x_on_screen in draw_start_x..draw_end_x {
            let dx_col = x_on_screen - sprite_info.screen_x; // Offset from sprite's left edge
            let rel_x_from_center = dx_col as f32 - eye_radius; // Horizontal distance from sprite's center

            // Check if this column is behind a wall. This is the crucial check.
            let ray_index = x_on_screen as usize;
            // if sprite_info.distance >= depth_buffer.get(ray_index).copied().unwrap_or(max_render_depth + 1.0) {
            //     continue; // This column of the sprite is behind a wall, skip drawing
            // }

            if sprite_info.distance >= depth_buffer.get(ray_index).copied().unwrap_or(f32::MAX) {
                continue;
            }


            match sprite_info.sprite_type {
                RenderableSprite::Player(_) => {
                    // Calculate vertical half-height for the current column of the sphere
                    let vertical_half_sq = eye_radius.powi(2) - rel_x_from_center.powi(2);
                    let vertical_half = if vertical_half_sq > 0.0 {
                        vertical_half_sq.sqrt()
                    } else {
                        0.0
                    };

                    let column_height = (vertical_half * 2.0).round() as u32;
                    let column_top = sprite_top_y + (sprite_info.sprite_height as f32 / 2.0 - vertical_half).round() as i32;

                    // Draw the main eye shape (red sphere)
                    canvas.set_draw_color(Color::RGB(
                        shaded_r,
                        (shaded_g as f32 * 0.2) as u8, // Slightly desaturate green/blue for red eye
                        (shaded_b as f32 * 0.2) as u8,
                    ));
                    let _ = canvas.fill_rect(Rect::new(
                        x_on_screen,
                        column_top,
                        1,
                        column_height.try_into().unwrap(),
                    ));

                    // Pupil (black center)
                    let pupil_radius = eye_radius / 3.0;
                    let pupil_vertical_half_sq = pupil_radius.powi(2) - rel_x_from_center.powi(2);
                    let pupil_vertical_half = if pupil_vertical_half_sq > 0.0 {
                        pupil_vertical_half_sq.sqrt()
                    } else {
                        0.0
                    };
                    let pupil_column_height = (pupil_vertical_half * 2.0).round() as u32;
                    let pupil_column_top = sprite_top_y + (sprite_info.sprite_height as f32 / 2.0 - pupil_vertical_half).round() as i32;

                    canvas.set_draw_color(Color::RGB(0, 0, 0));
                    let _ = canvas.fill_rect(Rect::new(
                        x_on_screen,
                        pupil_column_top,
                        1,
                        pupil_column_height.try_into().unwrap(),
                    ));
                },
                RenderableSprite::Projectile(_) => {
                    let proj_column_height = sprite_info.sprite_height;
                    // Projectiles usually align with the floor or center
                    // For a simple sphere/circle, let's keep it centered vertically
                    let proj_top_y = sprite_center_y - (proj_column_height / 2) as i32;

                    canvas.set_draw_color(Color::RGB(shaded_r, shaded_g, shaded_b));
                    let _ = canvas.fill_rect(Rect::new(
                        x_on_screen,
                        proj_top_y, // Use the centered top Y
                        1,
                        proj_column_height.try_into().unwrap(),
                    ));
                },
            }
        }
    }
}

/// Performs a raycast from a starting point in a given direction to find the
/// distance to the nearest wall or enemy player.
/// Returns the distance to the hit point.
pub fn raycast_for_projectile_range(
    start_x: f32,
    start_y: f32,
    dir_x: f32,
    dir_y: f32,
    map: &GameMap,
    players: &[Player],
    owner_name: &str, // Name of the player who fired, to exclude them from collision
    max_check_distance: f32, // Maximum distance to check (e.g., 20.0)
) -> f32 {
    let mut current_dist = 0.0;
    let step_size = 0.02; // Smaller step for more precise collision detection

    let player_hit_radius = 0.4; // Radius for player collision, consistent with Projectile::update

    while current_dist < max_check_distance {
        let test_x = start_x + dir_x * current_dist;
        let test_y = start_y + dir_y * current_dist;

        // --- Wall Collision Check ---
        let map_x = test_x.floor() as i32;
        let map_y = test_y.floor() as i32;

        if map_x < 0 || map_y < 0 || map_x >= map.width as i32 || map_y >= map.height as i32 {
            return current_dist; // Hit map bounds
        }
        if map.is_wall(map_x as usize, map_y as usize) {
            return current_dist; // Hit a wall
        }

        // --- Player Collision Check ---
        for p in players {
            // Skip collision with the projectile's owner and dead players
            if p.name == owner_name || !p.alive {
                continue;
            }

            // Calculate distance to the player's center
            let player_center_x = p.x + 0.5;
            let player_center_y = p.y + 0.5;
            let dist_to_player_center = ((test_x - player_center_x).powi(2) + (test_y - player_center_y).powi(2)).sqrt();

            if dist_to_player_center < player_hit_radius {
                return current_dist; // Hit a player
            }
        }

        current_dist += step_size;
    }

    max_check_distance // If nothing hit within max_check_distance
}

// Helper function to check line of sight between two points, avoiding walls
// fn has_line_of_sight(map: &GameMap, from_x: f32, from_y: f32, to_x: f32, to_y: f32) -> bool {
//     let dx = to_x - from_x;
//     let dy = to_y - from_y;
//     let distance = (dx * dx + dy * dy).sqrt();
//     let steps = (distance / 0.1).ceil() as usize; // Check every 0.1 units

//     for i in 0..=steps { // Iterate up to and including the target point
//         let t = if steps == 0 { 0.0 } else { i as f32 / steps as f32 };
//         let x = from_x + dx * t;
//         let y = from_y + dy * t;
//         let tx = x.floor() as usize;
//         let ty = y.floor() as usize;

//         if tx >= map.width.try_into().unwrap() || ty >= map.height.try_into().unwrap() {
//             return false; // Point is outside map boundaries
//         }

//         if map.is_wall(tx, ty) {
//             return false; // A wall blocks the line of sight
//         }
//     }

//     true // No walls found along the path
// }