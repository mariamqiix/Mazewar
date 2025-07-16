use std::collections::HashMap;
use std::io::ErrorKind;
use std::net::{SocketAddr, UdpSocket};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

mod game;
mod handler;
use game::map::Map;
use game::player::Player;
use handler::handle_message; 

pub const TICK_RATE: Duration = Duration::from_millis(16);
const SERVER_ADDRESS: &str = "0.0.0.0:34254"; // Use a constant for the server address

#[derive(Debug, Clone)]
struct Game {
    players: HashMap<SocketAddr, Player>,
    map: Option<Map>,
    difficulty: Option<u8>,
}

impl Game {
    // Resets the game state
    fn reset(&mut self) {
        println!("🔄 All players left. Resetting game state.");
        self.players.clear();
        self.map = None;
        self.difficulty = None;
    }
    fn remove_player(&mut self, addr: &SocketAddr) {
        if let Some(player) = self.players.remove(addr) {
            println!("➖ Player '{}' ({}) removed from game.", player.name, addr);
        } else {
            println!("⚠️ Attempted to remove non-existent player at {}", addr);
        }
    }
}

fn main() -> std::io::Result<()> {
    let socket = match UdpSocket::bind(SERVER_ADDRESS) {
        Ok(s) => {
            println!("✅ Server listening on {}", SERVER_ADDRESS);
            s
        }
        Err(e) => {
            eprintln!("❌ Error binding to {}: {}", SERVER_ADDRESS, e);
            // Provide specific guidance for common errors
            if e.kind() == ErrorKind::AddrInUse {
                eprintln!(
                    "💡 The address is already in use. Another instance of the server might be running, or another application is using port 34254."
                );
                eprintln!("   Please close the conflicting application or try a different port.");
            } else if e.kind() == ErrorKind::PermissionDenied {
                eprintln!(
                    "💡 Permission denied. You might need elevated privileges (e.g., run as administrator/root) to bind to this address/port."
                );
            }
            return Err(e); // Propagate the error to exit the program
        }
    };
    socket.set_nonblocking(true)?;

    let game = Arc::new(Mutex::new(Game {
        players: HashMap::new(),
        map: None,
        difficulty: None,
    }));

    let socket_recv = socket.try_clone()?;
    let game_recv = Arc::clone(&game);

    thread::spawn(move || {
        let mut buf = [0u8; 1024];
        loop {
            // Use recv_from in a loop to process all available messages
            // before sleeping. This is good for bursty traffic.
            match socket_recv.recv_from(&mut buf) {
                Ok((amt, src)) => {
                    if let Ok(msg) = std::str::from_utf8(&buf[..amt]) {
                        let msg = msg.trim().to_string();
                        let mut game = game_recv.lock().unwrap(); // Lock the game state
                        handle_message(&socket_recv, &mut game, &src, &msg);
                    } else {
                        eprintln!("⚠️ Received non-UTF8 message from {}", src);
                    }
                }
                Err(ref e) if e.kind() == ErrorKind::WouldBlock => {
                    // No data available, sleep for a bit to prevent busy-waiting
                    thread::sleep(Duration::from_micros(500));
                }
                Err(e) => {
                    // Other errors during receive (e.g., connection reset by peer)
                    eprintln!("❌ Error receiving from socket: {}", e);
                    // This error might indicate a client disconnected forcefully
                    // For UDP, we typically rely on client-sent "Exit" or timeouts
                    // However, you could check for specific error kinds related to closed connections
                    // and try to remove the client if possible, but UDP usually doesn't give this info.
                }
            }
        }
    });

    // Game loop that can also handle potential inactivity cleanup (if implemented later)
    loop {
        // Here you would typically process game logic,
        // send periodic updates, and potentially check for player inactivity.
        // For now, it just sleeps to keep the main thread alive.
        thread::sleep(TICK_RATE);

        // Example of a minimal game loop action:
        let mut game = game.lock().unwrap();
        // You could add periodic broadcasts here, or update game state
        // based on queued inputs from the receive thread.
        // For this example, we'll keep it simple as the handle_message
        // already broadcasts on specific events.

        // Check for game reset condition
        if game.players.is_empty() && game.map.is_some() {
            // Only reset if a map was generated
            game.reset();
        } 
    }
}

