use sdl2::pixels::Color;
use crate::game::{map::GameMap, player::Player};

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
        }
    }
}