use std::io::{self, Write};
use std::net::SocketAddr;

use crate::game::map::GameMap;
use crate::game::player::Player;

pub fn parse_server_message(msg: &str, _: &str) -> Option<(GameMap, Vec<Player>)> {
    let mut width = 0;
    let mut height = 0;
    let mut grid: Vec<String> = Vec::new();
    let mut players: Vec<Player> = Vec::new();

    for line in msg.lines() {
        if let Some(raw) = line.strip_prefix("Maze:") {
            let mut parts = raw.split('|');
            if let Some(dim) = parts.next() {
                let dims: Vec<&str> = dim.split(',').collect();
                if dims.len() == 2 {
                    width = dims[0].parse().ok()?;
                    height = dims[1].parse().ok()?;
                }
            }
            grid = parts.map(|s| s.to_string()).collect();
        } else if let Some(data) = line.strip_prefix("Update:") {
            for entry in data.split(':') {
                let parts: Vec<&str> = entry.split(',').collect();
                if parts.len() >= 5 {
                    let name = parts[0].trim().to_string();
                    let x = parts[1].parse().unwrap_or(0.0);
                    let y = parts[2].parse().unwrap_or(0.0);
                    let rotation = parts[3].parse().unwrap_or(0.0);
                    let health = parts[4].parse().unwrap_or(100);
        

                    players.push(Player {
                        name,
                        x,
                        y,
                        rotation,
                        health,
                        alive: true,
                        is_shooting: false, // This will be set by client input
                    });
                }
            }
        } else if let Some(data) = line.strip_prefix("Spawn:") {
            for entry in data.split(';') {
                let parts: Vec<&str> = entry.split(',').collect();
                if parts.len() >= 5 {
                    let name = parts[0].trim().to_string();
                    let x = parts[1].parse().unwrap_or(0.0);
                    let y = parts[2].parse().unwrap_or(0.0);
                    let rotation = parts[3].parse().unwrap_or(0.0);
                    let health = parts[4].parse().unwrap_or(100);

                    players.push(Player {
                        name,
                        x,
                        y,
                        rotation,
                        health,
                        alive: true,
                        is_shooting: false, // This will be set by client input
                    });
                }
            }
        }
    }

    if !grid.is_empty() && width > 0 && height > 0 {
        Some((
            GameMap {
                width,
                height,
                grid,
            },
            players,
        ))
    } else if !players.is_empty() {
        Some((
            GameMap {
                width: 0,
                height: 0,
                grid: vec![],
            },
            players,
        ))
    } else {
        None
    }
}
pub fn parse_player_entry(entry: &str) -> Option<Player> {
    let trimmed = if let Some(rest) = entry.strip_prefix("Update:") {
        rest
    } else if let Some(rest) = entry.strip_prefix("Spawn:") {
        rest
    } else {
        return None; // Neither Update: nor Spawn:
    };

    let parts: Vec<&str> = trimmed.split(',').collect();

    if parts.len() >= 5 {
        let name = parts[0].trim().to_string();
        let x = parts[1].parse().ok()?;
        let y = parts[2].parse().ok()?;
        let rotation = parts[3].parse().ok()?;
        let health = parts[4].parse().ok()?;

        Some(Player {
            name,
            x,
            y,
            rotation,
            health,
            alive: true,
            is_shooting: false,
        })
    } else {
        None
    }
}

pub fn parse_maze_only(msg: &str) -> Option<GameMap> {
    let mut width = 0;
    let mut height = 0;
    let mut grid: Vec<String> = Vec::new();

    for line in msg.lines() {
        if let Some(raw) = line.strip_prefix("Maze:") {
            let mut parts = raw.split('|');
            if let Some(dim) = parts.next() {
                let dims: Vec<&str> = dim.split(',').collect();
                if dims.len() == 2 {
                    width = dims[0].parse().ok()?;
                    height = dims[1].parse().ok()?;
                }
            }
            grid = parts.map(|s| s.to_string()).collect();
        }
    }

    Some(GameMap {
        width,
        height,
        grid,
    })
}

pub fn get_valid_ip() -> String {
    loop {
        print!("Enter server IP (e.g., 127.0.0.1:34254): ");
        io::stdout().flush().unwrap();
        let mut ip = String::new();
        io::stdin().read_line(&mut ip).unwrap();
        let ip = ip.trim().to_string();
        if let Ok(_) = ip.parse::<SocketAddr>() {
            return ip;
        } else {
            println!(
                "❌ Invalid IP address or port. Please enter a valid format like 127.0.0.1:34254"
            );
        }
    }
}

pub fn get_valid_username() -> String {
    loop {
        print!("Enter your username (1–10 chars): ");
        io::stdout().flush().unwrap();
        let mut username = String::new();
        io::stdin().read_line(&mut username).unwrap();
        let username = username.trim().to_string();
        if username.is_empty() {
            println!("❌ Username cannot be empty.");
        } else if username.len() > 10 {
            println!("❌ Username too long (max 10 characters).");
        } else {
            return username;
        }
    }
}

pub fn get_difficulty() -> u8 {
    loop {
        print!("Enter difficulty level (1 = Easy, 2 = Medium, 3 = Hard): ");
        io::stdout().flush().unwrap();
        let mut diff = String::new();
        io::stdin().read_line(&mut diff).unwrap();
        match diff.trim().parse::<u8>() {
            Ok(1..=3) => return diff.trim().parse().unwrap(),
            _ => println!("❌ Please enter a valid number (1–3)."),
        }
    }
}
