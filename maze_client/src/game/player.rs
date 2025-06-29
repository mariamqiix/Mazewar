#[derive(Debug, Clone)]
pub struct Player {
    pub name: String,
    pub x: f32,
    pub y: f32,
    pub rotation: f32,
    pub health: u32,
    pub alive: bool,
}

impl Player {
    // pub fn new(name: &str, x: f32, y: f32) -> Self {
    //     Player {
    //         name: name.to_string(),
    //         x,
    //         y,
    //         rotation: 0.0,
    //         health: 100,
    //         alive: true,
    //     }
    // }
}
