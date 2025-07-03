use rand::Rng;
use rand::seq::SliceRandom;

#[derive(Debug, Clone)]
pub struct Map {
    pub width: usize,
    pub height: usize,
    pub extra_deadends: usize,
    pub name: String,
    pub grid: Vec<Vec<char>>,
}

impl Map {
    pub fn generate(difficulty: u8) -> Self {
        // let (size, extra_deadends, name) = match difficulty {
        //     1 => (8, 5, "Small Maze"),
        //     2 => (12, 15, "Medium Maze"),
        //     3 => (20, 50, "Large Maze"),
        //     _ => (10, 10, "Default Maze"),
        // };
        let (size, extra_deadends, name) = (8, 5, "Small Maze");
        let width = size * 2 + 1;
        let height = size * 2 + 1;
        let mut grid = vec![vec!['#'; width]; height];
        let mut rng = rand::thread_rng();
        let choice = rng.gen_range(1..=3); // Choose map size

        // let (size, extra_deadends, name) = match choice {
        //     1 => (8, 5, "Small Maze"),
        //     2 => (12, 15, "Medium Maze"),
        //     3 => (20, 50, "Large Maze"),
        //     _ => unreachable!(),
        // };
        let (size, extra_deadends, name) = (8, 5, "Small Maze");

        let width = size * 2 + 1;
        let height = size * 2 + 1;
        let grid = vec![vec!['#'; width]; height];

        let mut map = Map {
            width,
            height,
            extra_deadends,
            name: name.to_string(),
            grid,
        };

        map.carve_maze();
        map
    }

    fn carve_maze(&mut self) {
        let mut rng = rand::thread_rng();
        let mut stack = vec![(1, 1)];
        self.grid[1][1] = ' ';

        let directions = [(0, -2), (0, 2), (-2, 0), (2, 0)];

        while let Some((x, y)) = stack.pop() {
            let mut neighbors = directions
                .iter()
                .filter_map(|(dx, dy)| {
                    let nx = x as isize + dx;
                    let ny = y as isize + dy;
                    if nx > 0 && ny > 0 && nx < self.width as isize && ny < self.height as isize {
                        let (nx, ny) = (nx as usize, ny as usize);
                        if self.grid[ny][nx] == '#' {
                            Some((nx, ny, (dx / 2, dy / 2)))
                        } else {
                            None
                        }
                    } else {
                        None
                    }
                })
                .collect::<Vec<_>>();

            neighbors.shuffle(&mut rng);

            for (nx, ny, (wx, wy)) in neighbors {
                if self.grid[ny][nx] == '#' {
                    self.grid[(y as isize + wy) as usize][(x as isize + wx) as usize] = ' ';
                    self.grid[ny][nx] = ' ';
                    stack.push((x, y));
                    stack.push((nx, ny));
                    break;
                }
            }
        }

        self.add_extra_deadends();
    }

    fn add_extra_deadends(&mut self) {
        let mut rng = rand::thread_rng();
        let mut added = 0;

        while added < self.extra_deadends {
            let x = rng.gen_range(1..self.width - 1);
            let y = rng.gen_range(1..self.height - 1);

            if self.grid[y][x] == '#' {
                let adjacent_paths = [
                    self.grid[y - 1][x],
                    self.grid[y + 1][x],
                    self.grid[y][x - 1],
                    self.grid[y][x + 1],
                ]
                .iter()
                .filter(|&&c| c == ' ')
                .count();

                if adjacent_paths == 1 {
                    self.grid[y][x] = ' ';
                    added += 1;
                }
            }
        }
    }
}
