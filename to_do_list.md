❌ What’s Missing (To-Do List)

🔌 Network & Game State
 Prompt for IP & username ✅ (done)
 Create UdpSocket and register with server ✅ (done)
 Receive and parse server messages
 Store parsed map and players in GameState struct
🧠 Parsing Logic
 Write parse_server_message() that returns GameMap + Vec<Player>
🖼️ Rendering
 Draw map walls as squares
 Draw player positions with different colors (you + others)
 Display FPS on screen
 (Optional) Draw minimap overlay in corner
⌨️ Input & Movement
 Convert key input into move:<dir> and send to server
🧪 Clean-up and Safety
 Add bounds checks and error handling
 Modularize code properly
 Print debug info when receiving state