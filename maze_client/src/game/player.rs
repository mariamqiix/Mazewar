use crate::GameMap;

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
        let collision_radius = 0.41;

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
}
