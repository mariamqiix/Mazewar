#[derive(Debug, Clone)]
pub struct GameMap {
    pub width: u32,
    pub height: u32,
    pub grid: Vec<String>, // Each string is a row, each char is a tile
}

impl GameMap {
    /// Check if a cell at (x, y) is a wall represented by '#'
    pub fn is_wall(&self, x: usize, y: usize) -> bool {
        if y < self.grid.len() {
            if let Some(row) = self.grid.get(y) {
                if let Some(ch) = row.chars().nth(x) {
                    return ch == '#';
                }
            }
        }
        false
    }

    // Debug-print the grid to console
    // pub fn print(&self) {
    //     for line in &self.grid {
    //         println!("{}", line);
    //     }
    // }
}
