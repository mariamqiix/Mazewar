use sdl2::pixels::Color;
// use sdl2::rect::Rect;
// use sdl2::render::Canvas;
// use sdl2::video::Window;

use crate::game::map::GameMap;
use crate::game::player::Player; // Needed for player collision checks

pub struct Projectile {
    pub x: f32, // Current X position in world coordinates
    pub y: f32, // Current Y position in world coordinates
    pub dir_x: f32, // Direction X component (unit vector)
    pub dir_y: f32, // Direction Y component (unit vector)
    pub distance_traveled: f32, // How far the projectile has traveled
    pub max_range: f32, // Maximum distance before disappearing
    pub alive: bool, // True if the projectile is still active
    pub color: Color, // The color of the projectile (base color)
    pub hit_impact: Option<(f32, f32)>, // Optional: stores impact coordinates if it hit something
    pub owner_name: String, // Store the name of the player who fired this projectile
}

impl Projectile {
    // Constructor to create a new projectile
    pub fn new(
        start_x: f32,
        start_y: f32,
        dir_x: f32,
        dir_y: f32,
        max_range: f32,
        color: Color,
        owner_name: String,
    ) -> Self {
        Projectile {
            x: start_x,
            y: start_y,
            dir_x,
            dir_y,
            distance_traveled: 0.0,
            max_range,
            alive: true,
            color,
            hit_impact: None,
            owner_name,
        }
    }

    // Updates the projectile's position and checks for collisions
    pub fn update(&mut self, delta_time: f32, map: &GameMap, players: &[Player]) {
        if !self.alive {
            return; // Don't update if already dead
        }

        // Reduced speed for better visual perception of movement
        let speed = 5.0; // Units per second; adjust for faster/slower projectiles
        let step = speed * delta_time; // Distance to move this frame

        // Calculate the next position
        let next_x = self.x + self.dir_x * step;
        let next_y = self.y + self.dir_y * step;

        // --- Collision Detection ---

        // Check for **wall collision** at the next position
        let map_x = next_x.floor() as i32;
        let map_y = next_y.floor() as i32;

        if map_x < 0 || map_y < 0 || map_x >= map.width as i32 || map_y >= map.height as i32 {
            // Out of map bounds
            self.alive = false;
            self.hit_impact = Some((next_x, next_y)); // Record impact point
            // println!("Projectile hit map bounds. Dead."); // Debug
            return;
        }
        if map.is_wall(map_x as usize, map_y as usize) {
            // Hit a wall
            self.alive = false;
            self.hit_impact = Some((next_x, next_y)); // Record impact point
            // println!("Projectile hit wall at ({}, {}). Dead.", map_x, map_y); // Debug
            return;
        }

        // Check for **player collision** (excluding the player who fired)
        for p in players {
            // Skip collision with the projectile's owner
            if p.name == self.owner_name {
                continue;
            }

            if !p.alive { // Don't hit dead players
                continue;
            }

            // Calculate distance to the player's center
            let player_center_x = p.x + 0.5;
            let player_center_y = p.y + 0.5;
            let dist_to_player_center = ((next_x - player_center_x).powi(2) + (next_y - player_center_y).powi(2)).sqrt();

            let player_hit_radius = 0.4; // A small radius for hitting players
            if dist_to_player_center < player_hit_radius {
                // Hit a player
                self.alive = false;
                self.hit_impact = Some((next_x, next_y)); // Record impact point
                // println!("Projectile hit player {} at ({:.2}, {:.2}). Dead.", p.name, next_x, next_y); // Debug
                return;
            }
        }

        // If no collision, update position and distance traveled
        self.x = next_x;
        self.y = next_y;
        self.distance_traveled += step;

        // Check if max range is reached
        if self.distance_traveled >= self.max_range {
            self.alive = false; // Disappear
            // println!("Projectile reached max range. Dead."); // Debug
        }
        // Debug: Print projectile's current state
        // println!("Projectile (Owner: {}): Pos ({:.2}, {:.2}), Dist: {:.2}, Alive: {}", self.owner_name, self.x, self.y, self.distance_traveled, self.alive);
    }

    // Draws the projectile on the canvas
    // pub fn draw(
    //     &self,
    //     canvas: &mut Canvas<Window>,
    //     player: &Player,
    //     screen_w: u32,
    //     screen_h: u32,
    //     fov: f32,
    //     depth_buffer: &[f32],
    // ) {
    //     if !self.alive {
    //         return;
    //     }

    //     let px = player.x + 0.5;
    //     let py = player.y + 0.5;
    //     let pa = player.rotation;

    //     // ✨ Increased segments for a more continuous and denser beam
    //     let num_segments = 40; // Increased from 20 to 40 for more dots/segments
    //     let segment_step_size = self.max_range / num_segments as f32; // Distance between segments
    //     let start_draw_dist = 0.3; // Start drawing closer to the player to ensure it looks connected

    //     for i in 0..num_segments {
    //         // Calculate distance for the start of this segment from the player's perspective
    //         let current_segment_start_dist = start_draw_dist + i as f32 * segment_step_size;

    //         // Only draw segments that are behind the current projectile head
    //         if current_segment_start_dist > self.distance_traveled {
    //             break;
    //         }

    //         // Calculate world coordinates for this segment (going from player's firing point)
    //         let segment_x = px + self.dir_x * current_segment_start_dist;
    //         let segment_y = py + self.dir_y * current_segment_start_dist;

    //         let dx = segment_x - px;
    //         let dy = segment_y - py;
    //         let distance_to_segment = (dx * dx + dy * dy).sqrt();

    //         if distance_to_segment < 0.1 || distance_to_segment.is_nan() {
    //             continue;
    //         }

    //         let angle_to_segment = dy.atan2(dx);
    //         let mut angle_diff = angle_to_segment - pa;

    //         while angle_diff > std::f32::consts::PI {
    //             angle_diff -= 2.0 * std::f32::consts::PI;
    //         }
    //         while angle_diff < -std::f32::consts::PI {
    //             angle_diff += 2.0 * std::f32::consts::PI;
    //         }

    //         if angle_diff.abs() > fov / 2.0 {
    //             continue;
    //         }

    //         let corrected_dist = (distance_to_segment * angle_diff.cos()).max(0.0001);
    //         let screen_x_center = ((angle_diff + fov / 2.0) / fov * screen_w as f32) as i32;

    //         if screen_x_center < 0 || screen_x_center >= screen_w as i32 {
    //             continue;
    //         }

    //         let ray_index = screen_x_center as usize;
    //         if ray_index < depth_buffer.len() && corrected_dist > depth_buffer[ray_index] {
    //             continue;
    //         }

    //         // Calculate fade based on distance along the projectile's *total* path
    //         // This makes the tail fade out and the head brighter.
    //         let progress_ratio = current_segment_start_dist / self.max_range;
    //         let fade_factor = (1.0 - progress_ratio).powf(1.0); // Linear fade along the laser
    //         let alpha = (fade_factor * 255.0).clamp(0.0, 255.0) as u8;

    //         // ✨ Base size adjustment for a thicker laser
    //         let base_laser_thickness = screen_h as f32 * 0.025; // Increased from 0.015 to make it significantly bigger/thicker

    //         let segment_width = (base_laser_thickness / corrected_dist).max(1.0) as u32;
    //         let segment_height = (base_laser_thickness / corrected_dist).max(1.0) as u32;

    //         // Calculate vertical screen position:
    //         let gun_offset_ratio = 0.25; // How far below the screen center the "gun" is
    //         let vertical_offset_at_distance_1 = screen_h as f32 * gun_offset_ratio;
    //         let vertical_offset = (vertical_offset_at_distance_1 / corrected_dist).max(0.0) as i32;

    //         let screen_y_center = (screen_h as i32 / 2) + vertical_offset;
    //         let screen_y_top = screen_y_center - (segment_height as i32 / 2);

    //         // Set draw color with fading alpha
    //         canvas.set_draw_color(Color::RGBA(self.color.r, self.color.g, self.color.b, alpha));

    //         // Draw the laser segment
    //         let _ = canvas.fill_rect(Rect::new(
    //             screen_x_center.saturating_sub((segment_width / 2) as i32), // Centered horizontally
    //             screen_y_top,
    //             segment_width,
    //             segment_height,
    //         ));
    //     }

    //     // 💥 Muzzle flash: if it's near the player (first small segment of travel)
    //     if self.distance_traveled < 0.8 { // Flash duration: appears briefly at the start
    //         let flash_size = (screen_h as f32 * 0.08).max(20.0) as u32; // Scale flash size, made slightly bigger
    //         let flash_x = (screen_w as i32 / 2) - (flash_size as i32 / 2);
    //         // Position flash slightly below the screen center, aligned with where the "gun" would be.
    //         let flash_y_offset = (screen_h as f32 * 0.15) as i32; // Adjust this for higher/lower flash
    //         let flash_y = (screen_h as i32 / 2) + flash_y_offset - (flash_size as i32 / 2);

    //         // Calculate alpha for a quick fade out for the muzzle flash
    //         let flash_alpha_fade = 1.0 - (self.distance_traveled / 0.8).min(1.0); // Fades from 1.0 to 0.0
    //         let flash_alpha = (flash_alpha_fade * 255.0).clamp(0.0, 255.0) as u8;

    //         // Bright yellow-white flash
    //         canvas.set_draw_color(Color::RGBA(255, 255, 200, flash_alpha));
    //         let _ = canvas.fill_rect(Rect::new(flash_x, flash_y, flash_size, flash_size));
    //     }
    // }

}