use crate::GameMap;
#[derive(Debug, Clone)]
pub struct Player {
    pub name: String,
    pub x: f32,
    pub y: f32,
    pub rotation: f32,
    pub health: u32,
    pub alive: bool,
    pub is_shooting: bool, // <-- New field
}

// impl Player {
//     // pub fn new(name: &str, x: f32, y: f32) -> Self {
//     //     Player {
//     //         name: name.to_string(),
//     //         x,
//     //         y,
//     //         rotation: 0.0,
//     //         health: 100,
//     //         alive: true,
//     //     }
//     // }
// }

// impl Player {
//     pub fn update(&mut self, command: &str, map: &GameMap) -> bool {
//         let move_speed = 0.1;
//         let rotate_speed = 0.5_f32.to_radians();

//         let is_walkable = |new_x: f32, new_y: f32| -> bool {
//             // Convert floating point coordinates to grid indices
//             let grid_x = new_x.floor() as i32;
//             let grid_y = new_y.floor() as i32;

//             // Check bounds
//             if grid_x < 0 || grid_y < 0 {
//                 return false;
//             }

//             let grid_x = grid_x as usize;
//             let grid_y = grid_y as usize;

//             // Check if coordinates are within map bounds
//             if grid_y >= map.grid.len() || grid_x >= map.grid[grid_y].len() {
//                 return false;
//             }

//             // Check if the cell is walkable (empty space)
//             map.grid[grid_y].chars().nth(grid_x) == Some(' ')
//         };

//         match command {
//             "Move:UP" => {
//                 let dx = self.rotation.cos() * move_speed;
//                 let dy = self.rotation.sin() * move_speed;
//                 let new_x = self.x + dx;
//                 let new_y = self.y + dy;
//                 if is_walkable(new_x, new_y) {
//                     self.x = new_x;
//                     self.y = new_y;
//                     return true;
//                 }
//             }
//             "Move:DOWN" => {
//                 let dx = -self.rotation.cos() * move_speed;
//                 let dy = -self.rotation.sin() * move_speed;
//                 let new_x = self.x + dx;
//                 let new_y = self.y + dy;
//                 if is_walkable(new_x, new_y) {
//                     self.x = new_x;
//                     self.y = new_y;
//                     return true;
//                 }
//             }
//             "Move:LEFT" => {
//                 let angle = self.rotation - std::f32::consts::FRAC_PI_2;
//                 let dx = angle.cos() * move_speed;
//                 let dy = angle.sin() * move_speed;
//                 let new_x = self.x + dx;
//                 let new_y = self.y + dy;
//                 if is_walkable(new_x, new_y) {
//                     self.x = new_x;
//                     self.y = new_y;
//                     return true;
//                 }
//             }
//             "Move:RIGHT" => {
//                 let angle = self.rotation + std::f32::consts::FRAC_PI_2;
//                 let dx = angle.cos() * move_speed;
//                 let dy = angle.sin() * move_speed;
//                 let new_x = self.x + dx;
//                 let new_y = self.y + dy;
//                 if is_walkable(new_x, new_y) {
//                     self.x = new_x;
//                     self.y = new_y;
//                     return true;
//                 }
//             }

//             "Rotate:LEFT" => {
//                 self.rotation -= rotate_speed;
//                 if self.rotation < 0.0 {
//                     self.rotation += 2.0 * std::f32::consts::PI;
//                 }
//             }
//             "Rotate:RIGHT" => {
//                 self.rotation += rotate_speed;
//                 if self.rotation >= 2.0 * std::f32::consts::PI {
//                     self.rotation -= 2.0 * std::f32::consts::PI;
//                 }
//             }
//             "Shoot" => {
//                 println!("{} shot!", self.name);
//             }
//             _ => {
//                 println!("Unknown command: {}", command);
//             }
//         }

//         false
//     }
// }

impl Player {
    pub fn update(&mut self, command: &str, map: &mut GameMap) -> bool {
        let move_speed = 0.05;
        let rotate_speed = 5.0_f32.to_radians();

        let is_walkable = |x: isize, y: isize| -> bool {
            x >= 0
                && y >= 0
                && y < map.grid.len() as isize
                && x < map.grid[y as usize].len() as isize
                && (map.grid[y as usize].chars().nth(x as usize) == Some(' ') || map.grid[y as usize].chars().nth(x as usize) == Some('F'))
        };

        match command {
            "Move:UP" => {
                let new_y = (self.y - move_speed).floor() as isize;
                let x = self.x.round() as isize;
                if is_walkable(x, new_y) {
                    self.y -= move_speed;
                    return true;
                } else {
                    self.y = self.y.floor();
                }
            }
            "Move:DOWN" => {
                let new_y = (self.y + move_speed).ceil() as isize;
                let x = self.x.round() as isize;
                if is_walkable(x, new_y) {
                    self.y += move_speed;
                    return true;
                } else {
                    self.y = self.y.ceil();
                }
            }
            "Move:LEFT" => {
                let new_x = (self.x - move_speed).floor() as isize;
                let y = self.y.round() as isize;
                if is_walkable(new_x, y) {
                    self.x -= move_speed;
                    return true;
                } else {
                    self.x = self.x.floor();
                }
            }
            "Move:RIGHT" => {
                let new_x = (self.x + move_speed).ceil() as isize;
                let y = self.y.round() as isize;
                if is_walkable(new_x, y) {
                    self.x += move_speed;
                    return true;
                } else {
                    self.x = self.x.ceil();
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
                self.shoot(map);
                self.is_shooting = true; // Set shooting state
            }
            _ => {
                println!("Unknown command: {}", command);
            }
        }

        false
    }

    fn shoot(&self, map: &mut GameMap) {
        let max_length = 5; // Fire line length
        let step = 1.0;

        // Flip the direction by negating the cosine and sine
        let dir_x = -self.rotation.cos();
        let dir_y = -self.rotation.sin();

        for i in 1..=max_length {
            let ray_x = self.x + dir_x * step * (i as f32);
            let ray_y = self.y + dir_y * step * (i as f32);

            let grid_x = ray_x.round() as isize;
            let grid_y = ray_y.round() as isize;

            if grid_y < 0
                || grid_y >= map.grid.len() as isize
                || grid_x < 0
                || grid_x >= map.grid[grid_y as usize].len() as isize
            {
                break;
            }

            if map.grid[grid_y as usize].chars().nth(grid_x as usize) != Some(' ') {
                break;
            }

            let row = &mut map.grid[grid_y as usize];
            let mut chars: Vec<char> = row.chars().collect();
            chars[grid_x as usize] = 'F';
            map.grid[grid_y as usize] = chars.into_iter().collect();

            println!("{} shot fire at ({}, {})", self.name, grid_x, grid_y);
        }

        // Optional: print the map
        for row in &map.grid {
            println!("{}", row);
        }
    }
}
