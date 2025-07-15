use crate::GameMap;
use crate::game::raycaster::raycast_for_projectile_range; // Import the raycasting function
use crate::game::projectile::Projectile; // Import the Projectile struct
use sdl2::pixels::Color; // Needed for projectile color

#[derive(Debug, Clone)]
pub struct Player {
    pub name: String,
    pub x: f32,
    pub y: f32,
    pub rotation: f32,
    pub health: u32,
    pub alive: bool,
    pub is_shooting: bool,
}

impl Player {
    pub fn update(&mut self, command: &str, map: &mut GameMap) -> bool {
        let move_speed = 0.1;
        let rotate_speed = 2.0_f32.to_radians();

        let is_walkable = |x: isize, y: isize| -> bool {
            x >= 0
                && y >= 0
                && y < map.grid.len() as isize
                && x < map.grid[y as usize].len() as isize
                && (map.grid[y as usize].chars().nth(x as usize) == Some(' ') || map.grid[y as usize].chars().nth(x as usize) == Some('F'))
        };

        match command {
            "Move:UP" => {
                let potential_new_y = self.y - move_speed;
                let target_grid_y = potential_new_y.floor() as isize;
                let current_grid_x = self.x.floor() as isize;

                if is_walkable(current_grid_x, target_grid_y) {
                    self.y = potential_new_y;
                    return true;
                } else {
                    self.y = (target_grid_y + 1) as f32;
                }
            }
            "Move:DOWN" => {
                let potential_new_y = self.y + move_speed;
                let target_grid_y = potential_new_y.ceil() as isize;
                let current_grid_x = self.x.floor() as isize;

                if is_walkable(current_grid_x, target_grid_y) {
                    self.y = potential_new_y;
                    return true;
                } else {
                    self.y = target_grid_y as f32 - 1.0;
                }
            }
            "Move:LEFT" => {
                let potential_new_x = self.x - move_speed;
                let target_grid_x = potential_new_x.floor() as isize;
                let current_grid_y = self.y.floor() as isize;

                if is_walkable(target_grid_x, current_grid_y) {
                    self.x = potential_new_x;
                    return true;
                } else {
                    self.x = (target_grid_x + 1) as f32;
                }
            }
            "Move:RIGHT" => {
                let potential_new_x = self.x + move_speed;
                let target_grid_x = potential_new_x.ceil() as isize;
                let current_grid_y = self.y.floor() as isize;

                if is_walkable(target_grid_x, current_grid_y) {
                    self.x = potential_new_x;
                    return true;
                } else {
                    self.x = target_grid_x as f32 - 1.0;
                }
            }
            "Rotate:LEFT" => {
                self.rotation -= rotate_speed;
                if self.rotation < 0.0 {
                    self.rotation += 2.0 * std::f32::consts::PI;
                }
            }
            "Rotate:RIGHT" => {
                self.rotation += rotate_speed;
                if self.rotation >= 2.0 * std::f32::consts::PI {
                    self.rotation -= 2.0 * std::f32::consts::PI;
                }
            }
            "Shoot" => {
                // The actual projectile creation will happen in the main game loop
                // after this function returns, as it needs access to all_players
                // and the active_projectiles collection.
                self.is_shooting = true; // Signal that the player is attempting to shoot
                return true; // Indicate that a shoot command was processed
            }
            _ => {
                println!("Unknown command: {}", command);
            }
        }

        false
    }

    /// Creates and returns a new Projectile based on the player's current state.
    /// This function performs a raycast to determine the projectile's maximum range.
    ///
    /// # Arguments
    /// * `map` - A reference to the game map for wall collision detection.
    /// * `all_players` - A slice of all players in the game for player collision detection.
    ///
    /// # Returns
    /// A new `Projectile` instance.
    pub fn shoot(&self, map: &GameMap, all_players: &[Player]) -> Projectile {
        // Projectile starts from player's center (adjust offset for gun barrel if desired)
        let projectile_start_x = self.x + 0.5;
        let projectile_start_y = self.y + 0.5;

        // Projectile direction is opposite of player's rotation (as per your current rendering/shooting logic)
        let proj_dir_x = -self.rotation.cos();
        let proj_dir_y = -self.rotation.sin();

        // Define a sufficiently large distance for the initial raycast,
        // ensuring it covers the entire playable area or beyond.
        let initial_max_check_distance = 100.0; // Units

        // Use the raycast_for_projectile_range function to find the actual maximum range
        // based on the first wall or player hit.
        let actual_max_range = raycast_for_projectile_range(
            projectile_start_x,
            projectile_start_y,
            proj_dir_x,
            proj_dir_y,
            map,
            all_players,
            &self.name.clone(), // Pass the owner's name to prevent self-collision
            initial_max_check_distance,
        );

        // Create and return the new Projectile with the dynamically determined max_range.
        Projectile::new(
            projectile_start_x,
            projectile_start_y,
            proj_dir_x,
            proj_dir_y,
            actual_max_range,
            Color::RGB(255, 165, 0), // Example: Orange projectile color
            self.name.clone(),
        )
    }
}
