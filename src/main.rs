mod game;
use game::*;
use ggez::input::keyboard::{self, KeyCode};
use ggez::{
    event::{self, EventHandler},
    graphics::{self, Canvas, Color, DrawParam, Mesh, Rect, Text, Drawable},
    Context, ContextBuilder, GameResult,
    conf::WindowMode,
};
use ggez::mint::Point2;
use pathfinding::prelude::astar;

const TILE_SIZE: f32 = 40.0;
const PLAYER_SIZE: f32 = 36.0;
const SPEED: f32 = 2.0;

struct GameState {
    maze: Maze,
    players: Vec<Player>,
    bot_tick: usize, // NEW: count updates for throttling bot movement
}

impl GameState {
    fn find_path(&self, start: (usize, usize), goal: (usize, usize)) -> Option<Vec<(usize, usize)>> {
        astar(
            &start,
            |&(x, y)| {
                let mut successors = vec![];
                let dirs = [(0,1), (1,0), (0,-1), (-1,0)];
                for (dx, dy) in dirs.iter() {
                    let nx = x as isize + dx;
                    let ny = y as isize + dy;
                    if nx >= 0 && ny >= 0 {
                        let (nx, ny) = (nx as usize, ny as usize);
                        if self.maze.grid.get(ny).and_then(|r| r.get(nx)) == Some(&0) {
                            successors.push(((nx, ny), 1));
                        }
                    }
                }
                successors
            },
            |&(x, y)| ((x as isize - goal.0 as isize).abs() + (y as isize - goal.1 as isize).abs()) as u32,
            |&p| p == goal,
        ).map(|(path, _)| path)
    }
}

impl EventHandler for GameState {
    fn update(&mut self, ctx: &mut Context) -> GameResult {
        self.bot_tick += 1;

        for i in 0..self.players.len() {
            let mut new_x = self.players[i].position.x;
            let mut new_y = self.players[i].position.y;

            if !self.players[i].is_bot {
                if keyboard::is_key_pressed(ctx, KeyCode::W) {
                    new_y -= SPEED;
                }
                if keyboard::is_key_pressed(ctx, KeyCode::S) {
                    new_y += SPEED;
                }
                if keyboard::is_key_pressed(ctx, KeyCode::A) {
                    new_x -= SPEED;
                }
                if keyboard::is_key_pressed(ctx, KeyCode::D) {
                    new_x += SPEED;
                }
            } else {
                // Bot throttled movement
                if self.bot_tick % 15 != 0 {
                    continue; // skip this frame
                }

                let target = (
                    (self.players[0].position.x / TILE_SIZE) as usize,
                    (self.players[0].position.y / TILE_SIZE) as usize,
                );
                let bot_pos = (
                    (self.players[i].position.x / TILE_SIZE) as usize,
                    (self.players[i].position.y / TILE_SIZE) as usize,
                );

                if let Some(path) = self.find_path(bot_pos, target) {
                    if path.len() > 1 {
                        let (nx, ny) = path[1];
                        new_x = nx as f32 * TILE_SIZE;
                        new_y = ny as f32 * TILE_SIZE;
                    }
                }
            }

            if is_valid_move(new_x, new_y, &self.maze) {
                self.players[i].position.x = new_x;
                self.players[i].position.y = new_y;
            }
        }

        Ok(())
    }

    fn draw(&mut self, ctx: &mut Context) -> GameResult {
        let mut canvas = Canvas::from_frame(ctx, Color::BLACK);

        for (y, row) in self.maze.grid.iter().enumerate() {
            for (x, &cell) in row.iter().enumerate() {
                if cell == 1 {
                    let rect = Rect::new(
                        x as f32 * TILE_SIZE,
                        y as f32 * TILE_SIZE,
                        TILE_SIZE,
                        TILE_SIZE,
                    );
                    let mesh = Mesh::new_rectangle(ctx, graphics::DrawMode::fill(), rect, Color::WHITE)?;
                    canvas.draw(&mesh, DrawParam::default());
                }
            }
        }

        for player in &self.players {
            let color = if player.is_bot { Color::GREEN } else { Color::RED };
            let rect = Rect::new(player.position.x, player.position.y, PLAYER_SIZE, PLAYER_SIZE);
            let mesh = Mesh::new_rectangle(ctx, graphics::DrawMode::fill(), rect, color)?;
            canvas.draw(&mesh, DrawParam::default());
        }

        let fps_text = Text::new(format!("FPS: {:.0}", ctx.time.fps()));
        canvas.draw(&fps_text, DrawParam::default().dest([10.0, 10.0]));

        canvas.finish(ctx)
    }
}

fn is_valid_move(x: f32, y: f32, maze: &Maze) -> bool {
    let corners = [
        (x, y),
        (x + PLAYER_SIZE - 0.1, y),
        (x, y + PLAYER_SIZE - 0.1),
        (x + PLAYER_SIZE - 0.1, y + PLAYER_SIZE - 0.1),
    ];

    for (x, y) in corners {
        let grid_x = (x / TILE_SIZE).floor() as usize;
        let grid_y = (y / TILE_SIZE).floor() as usize;

        if maze.grid.get(grid_y).and_then(|row| row.get(grid_x)) != Some(&0) {
            return false;
        }
    }

    true
}

fn main() -> GameResult {
    let maze = Maze::from_file("assets/maps/level1.txt");

    let width = (maze.grid[0].len() as f32) * TILE_SIZE;
    let height = (maze.grid.len() as f32) * TILE_SIZE;

    let (ctx, event_loop) = ContextBuilder::new("multiplayer_fps", "your_name")
        .add_resource_path("./assets")
        .window_mode(WindowMode::default().dimensions(width, height))
        .build()?;

    let player = Player {
        name: "player1".to_string(),
        position: Point2 { x: TILE_SIZE, y: TILE_SIZE },
        direction: Direction::Down,
        is_bot: false,
    };

    let bot = Player {
        name: "bot1".to_string(),
        position: Point2 { x: TILE_SIZE * 3.0, y: TILE_SIZE * 3.0 },
        direction: Direction::Right,
        is_bot: true,
    };

    let state = GameState {
        maze,
        players: vec![player, bot],
        bot_tick: 0, // Init bot tick
    };

    event::run(ctx, event_loop, state)
}
