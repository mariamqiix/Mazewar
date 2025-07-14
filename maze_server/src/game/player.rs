use rand::Rng;
use rand::seq::SliceRandom;
use std::collections::HashSet;
//use std::time::Instant;

use crate::game::map::Map;

#[derive(Debug, Clone)]
pub struct Player {
    pub name: String,
    pub x: usize,
    pub y: usize,
    pub direction: Direction,
    pub health: u32,
    pub score: u32,
    pub kills: u32,
    pub deaths: u32,
    pub alive: bool, // <--- ADD THIS LINE
    //pub last_seen: Instant,
}

#[derive(Debug, Clone, Copy)]
pub enum Direction {
    Up,
    Down,
    Left,
    Right,
}

impl Direction {
    pub fn to_angle(self) -> f32 {
        match self {
            Direction::Up => 0.0,
            Direction::Right => 90.0,
            Direction::Down => 180.0,
            Direction::Left => 270.0,
        }
    }

    pub fn from_angle(angle: f32) -> Direction {
        match (angle.round() as i32).rem_euclid(360) {
            0 => Direction::Up,
            90 => Direction::Right,
            180 => Direction::Down,
            270 => Direction::Left,
            _ => Direction::Up,
        }
    }

    pub fn rotate_left(self) -> Direction {
        Self::from_angle(self.to_angle() - 90.0)
    }

    pub fn rotate_right(self) -> Direction {
        Self::from_angle(self.to_angle() + 90.0)
    }
}

#[allow(unused_assignments)]
impl Player {
    /// Creates a new player at a random unoccupied position on the map
    pub fn new(name: &str, _ip_address: &str, map: &Map, taken_positions: &HashSet<(usize, usize)>) -> Self {
        let mut rng = rand::thread_rng();
        let (mut x, mut y) = (0, 0);
        let mut dir = Direction::Up;

        loop {
            let try_x = rng.gen_range(1..map.width - 1);
            let try_y = rng.gen_range(1..map.height - 1);

            if map.grid[try_y][try_x] == ' ' && !taken_positions.contains(&(try_x, try_y)) {
                x = try_x;
                y = try_y;

                let mut dirs = vec![];
                if map.grid[y - 1][x] == ' ' { dirs.push(Direction::Up); }
                if map.grid[y + 1][x] == ' ' { dirs.push(Direction::Down); }
                if map.grid[y][x - 1] == ' ' { dirs.push(Direction::Left); }
                if map.grid[y][x + 1] == ' ' { dirs.push(Direction::Right); }

                if let Some(chosen) = dirs.choose(&mut rng) {
                    dir = *chosen;
                }

                break;
            }
        }

        Player {
            name: name.to_string(),
            x,
            y,
            direction: dir,
            health: 100,
            score: 0,
            kills: 0,
            deaths: 0,
            alive: true, // <--- Initialize this field
            //last_seen: Instant::now(),
        }
    }

    pub fn move_player(&mut self, x: f32, y: f32, dir: Direction) {
        self.x = x as usize;
        self.y = y as usize;
        self.direction = dir;
    }

    pub fn take_damage(&mut self, amount: u32) {
        if self.health > amount {
            self.health -= amount;
        } else {
            self.health = 0;
            self.deaths += 1;
            // When health drops to 0, mark player as not alive
            self.alive = false; // <--- Set to false when health is 0
        }
    }

    pub fn add_kill(&mut self) {
        self.kills += 1;
        self.score += 100;
    }

    pub fn respawn(&mut self, base_x: usize, base_y: usize) {
        self.health = 100;
        self.x = base_x;
        self.y = base_y;
        self.alive = true; // <--- Set to true on respawn
    }
}