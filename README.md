
# 🕹️ Maze Wars: Multiplayer FPS Game (Rust + SDL2 + UDP)

A complete first-person multiplayer shooter game inspired by **Maze Wars**, implemented in **Rust** with **SDL2 graphics**, a **custom UDP server**, and procedural maze levels of increasing difficulty.

---

## 📦 Project Overview

This game is a reimagined version of the classic Maze Wars using modern technologies. Players navigate a maze, shoot projectiles, and interact in real-time through a custom client-server architecture.

### 🎯 Key Features
- **Multiplayer** support for 10+ players
- **Minimap** showing player location and full maze layout
- **Real-time FPS Display** (target >50 FPS)
- **3 Difficulty Levels** with complex maze designs
- **Client-Server Communication** using UDP
- **Cross-machine support** (LAN or same-device client/server)

---

## 🗂️ Project Structure

```
multiplayer-fps/
├── maze_client/         # SDL2-based FPS game client
│   ├── src/
│   │   ├── main.rs
│   │   ├── helper.rs
│   │   └── game/
│   │       ├── mod.rs
│   │       ├── map.rs
│   │       ├── player.rs
│   │       ├── projectile.rs
│   │       └── raycaster.rs
│   └── Cargo.toml
│
├── maze_server/         # UDP Game Server
│   ├── src/
│   │   ├── main.rs       # Initializes server, listens for clients
│   │   ├── handler.rs    # Handles incoming packets and events
│   │   └── game/
│   │       ├── mod.rs
│   │       ├── map.rs
│   │       └── player.rs
│   └── Cargo.toml
│
├── project_description/ # Assignment brief (optional)
├── audit_questions/     # For evaluation (optional)
└── README.md            # ← You're here!
```

---

## 🚀 Getting Started

### ✅ Prerequisites

- Rust toolchain (`cargo`, `rustc`)
- SDL2 (for client)
  ```bash
  sudo apt install libsdl2-dev
  ```

---

### 🧠 Run Server

```
cd maze_server
cargo run
```

- Server listens for UDP clients on port `34254`

---

### 🕹️ Run Client

```
cd maze_client
cargo run
```

- You'll be prompted:
  ```
  Enter IP Address: 192.168.1.10:34254
  Enter Name: YourUsername
  ```

> You can run the server on the same machine using `127.0.0.1:34254`

---

## 🎮 Gameplay Controls

| Key      | Action          |
|----------|------------------|
| `W`      | Move Forward     |
| `A`      | Move Left        |
| `S`      | Move Backward    |
| `D`      | Move Right       |
| `Mouse`  | Look / Aim       |
| `Click`  | Shoot Projectile |
| `Esc`    | Exit Game        |

---

## 📊 Performance

- Goal: Maintain **> 50 FPS**
- Efficient raycasting & rendering
- Lightweight UDP packets

---

## ✨ Bonus Objectives (Planned or Optional)

- [ ] Procedural Maze Generator
- [ ] AI Player Bots
- [ ] In-game Level Editor
- [ ] Saved Hosts / Server Aliases

---

## 🧪 Technologies Used

- `Rust` for performance and safety
- `SDL2` for graphics and input
- `UDP` (via `std::net::UdpSocket`) for low-latency networking
- `Raycasting` for 3D maze effect
- `serde`, `bincode` for data serialization (if used)

---

## 👥 Contributors
Ruqaya Helal
Maryam Abbas
