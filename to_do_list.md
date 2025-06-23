# Multiplayer FPS — Maze Wars Clone

This is the implementation to-do list for building a UDP-based Maze Wars–style multiplayer FPS in Rust.
We’ll build it step by step, starting with basic functionality and progressing toward advanced features and bonuses.

---

## ✅ Phase 0: Project Setup
- [ ] Initialize a new Rust project: `cargo new multiplayer_fps`
- [ ] Set up `ggez` for graphics and input
- [ ] Set up `serde` and `bincode` for message serialization (UDP)
- [ ] Create project folder structure:
  - `src/main.rs`
  - `src/client/`
  - `src/server/`
  - `src/game/`
  - `assets/maps/`

---

## 🎮 Phase 1: Game Engine Basics
- [ ] Define core game types: `Player`, `Position`, `Direction`, `Maze`, `Level`
- [ ] Implement maze parsing & loading from text/map files
- [ ] Render the maze grid using `ggez::graphics`
- [ ] Add player rendering & movement (arrow keys or WASD)
- [ ] Add mini-map rendering with player position
- [ ] Display FPS counter on screen using `ggez::timer`

---

## 🌐 Phase 2: Networking — UDP Client/Server
### Server
- [ ] Start a UDP socket to listen for clients
- [ ] Accept incoming players (up to 10)
- [ ] Track state of all connected players
- [ ] Broadcast global game state at regular intervals

### Client
- [ ] Prompt for server IP and username at launch
- [ ] Connect to the server over UDP
- [ ] Send player input (movement/shooting) to server
- [ ] Receive and render game state from server

---

## 🧠 Phase 3: Gameplay Logic
- [ ] Implement basic shooting mechanic (directional hit scan)
- [ ] Add player hitboxes and damage
- [ ] Add respawn after death
- [ ] Sync player positions & game state via server
- [ ] Implement multiple levels with increasing maze complexity

---

## 🗺️ Phase 4: Map & Level System
- [ ] Support loading 3+ different maps
- [ ] Add difficulty rating based on dead ends / complexity
- [ ] Store map files in `/assets/maps/level1.txt`, etc.
- [ ] Add level switching logic on server/client side

---

## 💎 Bonus Features (Optional)
- [ ] Add procedural maze generator (DFS / Prim’s algorithm)
- [ ] Add A.I. bots that roam the maze and shoot
- [ ] Implement in-game level editor UI
- [ ] Save/load maze files from the level editor
- [ ] Replace command line IP/name prompt with GUI prompt
- [ ] Add server history/alias feature

---

## 📈 Performance Targets
- [ ] Maintain 50+ FPS on client under normal conditions
- [ ] Efficient serialization and state broadcasting
- [ ] Handle 10+ players without lag on local network

---

## 📁 Assets & Utilities
- [ ] Maze maps (text format)
- [ ] UI elements (crosshair, minimap border, etc.)
- [ ] Sound effects (optional)
- [ ] Logging system (optional)

---

Let’s start with Phase 0 — once confirmed, we can set up the initial structure and begin implementation.
