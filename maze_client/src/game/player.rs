use rand::Rng;
use rand::prelude::SliceRandom;
use crate::game::map::Map;

#[derive(Debug, Clone)]
pub struct Player {
    pub name: String,
    pub ip_address: String,
    pub x: usize,
    pub y: usize,
    pub score: u32,
    pub health: u32,
    pub kills: u32,
    pub deaths: u32,
    pub direction: Direction,
}

#[derive(Debug, Clone, Copy)]
pub enum Direction {
    Up,
    Down,
    Left,
    Right,
}

impl Player {
    pub fn new(name: &str, ip_address: &str, map: &Map) -> Self {
        let mut rng = rand::thread_rng();
        let mut x: usize = 0;
        let mut y: usize = 0;
        let mut direction = Direction::Up;

        // Try to find a valid empty spot in the maze
        loop {
            let try_x = rng.gen_range(1..map.width - 1);
            let try_y = rng.gen_range(1..map.height - 1);

            if map.grid[try_y][try_x] == ' ' {
                x = try_x;
                y = try_y;

                let mut valid_dirs = vec![];

                if map.grid[y.wrapping_sub(1)][x] == ' ' {
                    valid_dirs.push(Direction::Up);
                }
                if map.grid[y + 1][x] == ' ' {
                    valid_dirs.push(Direction::Down);
                }
                if map.grid[y][x.wrapping_sub(1)] == ' ' {
                    valid_dirs.push(Direction::Left);
                }
                if map.grid[y][x + 1] == ' ' {
                    valid_dirs.push(Direction::Right);
                }

                if let Some(&dir) = valid_dirs.choose(&mut rng) {
                    direction = dir;
                }

                break;
            }
        }

        Player {
            name: name.to_string(),
            ip_address: ip_address.to_string(),
            x,
            y,
            score: 0,
            health: 100,
            kills: 0,
            deaths: 0,
            direction,
        }
    }

    pub fn move_player(&mut self, dir: Direction, map: &Map) {
        let (dx, dy) = match dir {
            Direction::Up => (0, -1),
            Direction::Down => (0, 1),
            Direction::Left => (-1, 0),
            Direction::Right => (1, 0),
        };

        let new_x = self.x as isize + dx;
        let new_y = self.y as isize + dy;

        if new_x >= 0
            && new_y >= 0
            && new_x < map.width as isize
            && new_y < map.height as isize
            && map.grid[new_y as usize][new_x as usize] == ' '
        {
            self.x = new_x as usize;
            self.y = new_y as usize;
            self.direction = dir;
        } else {
            println!(
                "Blocked! Cannot move {:?} from ({}, {})",
                dir, self.x, self.y
            );
        }
    }

    pub fn take_damage(&mut self, amount: u32) {
        if self.health <= amount {
            self.health = 0;
            self.deaths += 1;
            println!("{} has died!", self.name);
        } else {
            self.health -= amount;
        }
    }

    pub fn respawn(&mut self, x: usize, y: usize) {
        self.x = x;
        self.y = y;
        self.health = 100;
        println!("{} has respawned at ({}, {})", self.name, x, y);
    }

    pub fn add_kill(&mut self) {
        self.kills += 1;
        self.score += 100;
    }

    pub fn status(&self) {
        println!(
            "[{}] Pos: ({}, {}) | HP: {} | Score: {} | Kills: {} | Deaths: {}",
            self.name, self.x, self.y, self.health, self.score, self.kills, self.deaths
        );
    }

    pub fn from_network(name: String, x: f32, y: f32, dir_angle: f32) -> Self {
        let direction = match (dir_angle.round() as i32) % 360 {
            0 => Direction::Up,
            90 => Direction::Right,
            180 => Direction::Down,
            270 => Direction::Left,
            _ => Direction::Up,
        };

        Player {
            name,
            ip_address: String::from("network"),
            x: x.round() as usize,
            y: y.round() as usize,
            score: 0,
            health: 100,
            kills: 0,
            deaths: 0,
            direction,
        }
    }
}
