use ggez::mint::Point2;
use std::fs::read_to_string;

#[derive(Debug, Clone, Copy)]
pub enum Direction {
    Up,
    Down,
    Left,
    Right,
}

#[derive(Debug, Clone)]
pub struct Player {
    pub name: String,
    pub position: Point2<f32>,
    pub direction: Direction,
    pub is_bot: bool,
}

#[derive(Debug, Clone)]
pub struct Maze {
    pub grid: Vec<Vec<u8>>, // 0 = empty, 1 = wall
    pub width: usize,
    pub height: usize,
}


impl Maze {
    pub fn from_file(path: &str) -> Self {
        let content = read_to_string(path).expect("Failed to read maze file");
        let mut grid = vec![];

        for line in content.lines() {
            let row = line.chars()
                .map(|c| if c == '1' { 1 } else { 0 })
                .collect::<Vec<u8>>();
            grid.push(row);
        }

        let height = grid.len();
        let width = grid[0].len();

        Maze { grid, width, height }
    }
}
