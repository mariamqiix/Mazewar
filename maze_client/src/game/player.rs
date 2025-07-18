use crate::GameMap;
// use crate::game::raycaster::raycast_for_projectile_range;
// use crate::game::projectile::Projectile;
// use sdl2::pixels::Color;

#[derive(Debug, Clone)]
#[allow(dead_code)]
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
        let collision_radius = 0.4;

        let is_walkable_radius = |x: f32, y: f32| -> bool {
            let check_offsets = [
                (-collision_radius, -collision_radius),
                ( collision_radius, -collision_radius),
                (-collision_radius,  collision_radius),
                ( collision_radius,  collision_radius),
            ];

            check_offsets.iter().all(|(dx, dy)| {
                let cx = (x + dx).round() as isize;
                let cy = (y + dy).round() as isize;

                cx >= 0
                    && cy >= 0
                    && cy < map.grid.len() as isize
                    && cx < map.grid[cy as usize].len() as isize
                    && (map.grid[cy as usize].chars().nth(cx as usize) == Some(' ')
                        || map.grid[cy as usize].chars().nth(cx as usize) == Some('F'))
            })
        };

        match command {
            "Move:UP" => {
                let new_y = self.y - move_speed;
                if is_walkable_radius(self.x, new_y) {
                    self.y = new_y;
                    return true;
                }
            }
            "Move:DOWN" => {
                let new_y = self.y + move_speed;
                if is_walkable_radius(self.x, new_y) {
                    self.y = new_y;
                    return true;
                }
            }
            "Move:LEFT" => {
                let new_x = self.x - move_speed;
                if is_walkable_radius(new_x, self.y) {
                    self.x = new_x;
                    return true;
                }
            }
            "Move:RIGHT" => {
                let new_x = self.x + move_speed;
                if is_walkable_radius(new_x, self.y) {
                    self.x = new_x;
                    return true;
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
                self.is_shooting = true;
                return true;
            }
            _ => {
                println!("Unknown command: {}", command);
            }
        }

        false
    }

    pub fn update_info(&mut self, x: f32, y: f32, rotation: f32, health: u32) {
        self.x = x;
        self.y = y;
        self.rotation = rotation;
        self.health = health;
    }
    // pub fn shoot(&self, map: &GameMap, all_players: &[Player]) -> Projectile {
    //     let projectile_start_x = self.x + 0.5;
    //     let projectile_start_y = self.y + 0.5;
    //     let proj_dir_x = -self.rotation.cos();
    //     let proj_dir_y = -self.rotation.sin();
    //     let initial_max_check_distance = 100.0;

    //     let actual_max_range = raycast_for_projectile_range(
    //         projectile_start_x,
    //         projectile_start_y,
    //         proj_dir_x,
    //         proj_dir_y,
    //         map,
    //         all_players,
    //         &self.name.clone(),
    //         initial_max_check_distance,
    //     );

    //     Projectile::new(
    //         projectile_start_x,
    //         projectile_start_y,
    //         proj_dir_x,
    //         proj_dir_y,
    //         actual_max_range,
    //         Color::RGB(255, 165, 0),
    //         self.name.clone(),
    //     )
    // }
}
