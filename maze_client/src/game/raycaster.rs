use sdl2::pixels::Color;
use sdl2::rect::Rect;
use sdl2::render::Canvas;
use sdl2::video::Window;

use crate::game::map::GameMap;
use crate::game::player::Player;
use crate::game::projectile::Projectile;

pub fn render_scene(
    canvas: &mut Canvas<Window>,
    map: &GameMap,
    player: &Player,
    players: &[Player], // Changed to slice to avoid cloning
    active_projectiles: &mut Vec<Projectile>, // NEW: Added parameter for active projectiles
) {
    let (screen_w, screen_h) = canvas.output_size().unwrap();
    // max_depth for depth_buffer should ideally match max_depth for raycasting
    let max_render_depth = 20.0; // Max distance for rendering walls and sprites
    let mut depth_buffer = vec![max_render_depth; screen_w as usize];

    let fov: f32 = std::f32::consts::FRAC_PI_2; // 90 degrees Field of View
    let num_rays = screen_w as usize;
    let angle_step = fov / num_rays as f32;

    // Player's exact position (center of the cell) and rotation
    let px = player.x as f32 + 0.5;
    let py = player.y as f32 + 0.5;
    let pa = player.rotation;

    // --- Wall Raycasting ---
    for ray in 0..num_rays {
        // Calculate the angle for the current ray
        let ray_angle: f32 = pa - fov / 2.0 + ray as f32 * angle_step;
        let ray_dir_x = ray_angle.cos();
        let ray_dir_y = ray_angle.sin();

        let mut dist = 0.0; // Distance traveled by the ray
        let step_size = 0.02; // How far the ray advances in each step

        while dist < max_render_depth {
            // Calculate the world coordinates of the current point along the ray
            let test_x = (px + ray_dir_x * dist).floor() as i32;
            let test_y = (py + ray_dir_y * dist).floor() as i32;

            // Check if the ray is out of map bounds
            if test_x < 0 || test_y < 0 || test_x >= map.width as i32 || test_y >= map.height as i32
            {
                break; // Ray went out of bounds, stop
            }

            // Check if the current map cell is a wall
            if map.is_wall(test_x as usize, test_y as usize) {
                // Correct for fisheye effect: project distance onto the camera plane
                let corrected_dist = (dist * (ray_angle - pa).cos()).max(0.0001);
                // Calculate wall height on screen based on corrected distance
                let wall_height = (screen_h as f32 / corrected_dist).round() as u32;

                // Calculate shading based on distance (closer walls are brighter)
                let shade =
                    ((255.0 / (1.0 + corrected_dist * corrected_dist * 0.1)).min(255.0)) as u8;

                // Draw the wall segment
                canvas.set_draw_color(Color::RGB(shade, shade, shade));
                let _ = canvas.fill_rect(Rect::new(
                    ray as i32,
                    (screen_h / 2).saturating_sub(wall_height / 2) as i32, // Top-Y for wall segment
                    1, // 1 pixel wide column
                    wall_height.try_into().unwrap(), // Convert u32 to i32
                ));

                // Draw ceiling (darker color)
                canvas.set_draw_color(Color::RGB(30, 30, 30));
                let _ = canvas.fill_rect(Rect::new(
                    ray as i32,
                    0,
                    1,
                    (screen_h / 2).saturating_sub(wall_height / 2).try_into().unwrap(), // Convert u32 to i32
                ));

                // Draw floor (slightly brighter than ceiling)
                canvas.set_draw_color(Color::RGB(50, 50, 50));
                let _ = canvas.fill_rect(Rect::new(
                    ray as i32,
                    (screen_h / 2 + wall_height / 2) as i32,
                    1,
                    screen_h.saturating_sub(screen_h / 2 + wall_height / 2).try_into().unwrap(), // Convert u32 to i32
                ));

                // Store the corrected distance in the depth buffer for sprite rendering
                depth_buffer[ray] = corrected_dist;
                break; // Wall found, stop this ray
            }

            dist += step_size;
        }
    }

    // --- Player Sprite Rendering (Circular Eye Drawing) ---
    for p in players {
        // Skip self and dead players
        if p.name == player.name || !p.alive {
            continue;
        }

        // Calculate relative position and distance to other player
        let dx = p.x + 0.5 - px;
        let dy = p.y + 0.5 - py;
        let distance = (dx * dx + dy * dy).sqrt();

        // Calculate angle to other player relative to current player's view
        let angle_to_player = dy.atan2(dx);
        let mut angle_diff = angle_to_player - pa;

        // Normalize angle_diff to be within -PI to PI
        while angle_diff > std::f32::consts::PI {
            angle_diff -= 2.0 * std::f32::consts::PI;
        }
        while angle_diff < -std::f32::consts::PI {
            angle_diff += 2.0 * std::f32::consts::PI;
        }

        // Field of view check: only render if player is within FOV
        if angle_diff.abs() > fov / 2.0 {
            continue;
        }

        // Line of sight check: ensure no wall is blocking the view to the player
        let to_x = p.x + 0.5;
        let to_y = p.y + 0.5;
        if !has_line_of_sight(map, px, py, to_x, to_y) {
            continue;
        }

        // Calculate screen X position for the center of the player sprite
        let screen_x = ((angle_diff + fov / 2.0) / fov * screen_w as f32) as i32;

        // Corrected distance for perspective scaling of sprite
        let corrected_dist = (distance * angle_diff.cos()).max(0.0001); // Use angle_diff directly

        // Calculate sprite height on screen
        let sprite_height = (screen_h as f32 / corrected_dist).round() as u32;

        // --- CIRCULAR EYE DRAWING ---
        let eye_radius = (sprite_height as f32 / 2.5).max(4.0); // Radius of the circular eye
        //let eye_center_x = screen_x;
        let eye_center_y = screen_h as i32 / 2; // Vertically centered

        // Iterate through columns to draw the circular sprite
        for dx_col in -(eye_radius as i32)..=(eye_radius as i32) {
            let x_offset = dx_col as f32;

            // Calculate vertical half-height for the current column of the circle
            let vertical_half = (eye_radius.powi(2) - x_offset.powi(2)).sqrt();
            let column_height = (vertical_half * 2.0) as u32;
            let column_top = eye_center_y - vertical_half as i32;

            let column_x_on_screen = screen_x + dx_col;

            // Check if column is within screen bounds and behind a wall (using depth buffer)
            if column_x_on_screen < 0 || column_x_on_screen >= screen_w as i32 {
                continue;
            }
            let ray_index = column_x_on_screen as usize;
            if ray_index >= depth_buffer.len() || corrected_dist > depth_buffer[ray_index] {
                continue; // This part of the sprite is behind a wall or out of bounds
            }

            // Calculate brightness for shading the eye
            let brightness = ((1.0 - (x_offset.abs() / eye_radius)) * 255.0) as u8;

            // Draw the main eye shape (black outline/background)
            canvas.set_draw_color(Color::RGB(0, 0, 0));
            let _ = canvas.fill_rect(Rect::new(
                column_x_on_screen,
                column_top,
                1,
                column_height.try_into().unwrap(), // Convert u32 to i32
            ));

            // Draw sclera (white part of the eye)
            canvas.set_draw_color(Color::RGB(brightness, brightness, brightness));
            let sclera_height = column_height / 2;
            let sclera_top = column_top + (column_height as i32 / 4);
            let _ = canvas.fill_rect(Rect::new(
                column_x_on_screen,
                sclera_top,
                1,
                sclera_height.try_into().unwrap(), // Convert u32 to i32
            ));

            // Draw iris (colored part)
            canvas.set_draw_color(Color::RGB(
                (brightness as f32 * 0.5) as u8,
                (brightness as f32 * 0.3) as u8,
                brightness,
            )); // Blueish iris
            let iris_height = column_height / 6;
            let iris_top = column_top + (column_height as i32 / 2) - (iris_height as i32 / 2);

            // Draw iris pixels (simplified for performance)
            let iris_radius = iris_height as f32 / 2.0;
            for dy_iris in 0..iris_height as i32 {
                let y_iris = iris_top + dy_iris;
                let rel_y_iris = dy_iris as f32 - iris_radius;
                // Corrected circle equation for dx_circle
                let dx_circle_iris = (iris_radius * iris_radius - rel_y_iris * rel_y_iris)
                    .sqrt()
                    .round() as i32;

                for x_off_iris in -dx_circle_iris..=dx_circle_iris {
                    let x_iris = column_x_on_screen + x_off_iris;
                    if x_iris >= 0
                        && (x_iris as usize) < depth_buffer.len()
                        && corrected_dist <= depth_buffer[x_iris as usize]
                    {
                        canvas.set_draw_color(Color::RGB(
                            (brightness as f32 * 0.5) as u8,
                            (brightness as f32 * 0.3) as u8,
                            brightness,
                        ));
                        let _ = canvas.draw_point((x_iris, y_iris));
                    }
                }
            }

            // Draw pupil (black center)
            canvas.set_draw_color(Color::RGB(0, 0, 0));
            let pupil_height = column_height / 6;
            let pupil_top = column_top + (column_height as i32 / 2) - (pupil_height as i32 / 2);

            let pupil_radius = pupil_height as f32 / 2.0;
            for dy_pupil in 0..pupil_height as i32 {
                let y_pupil = pupil_top + dy_pupil;
                let rel_y_pupil = dy_pupil as f32 - pupil_radius;
                // Corrected circle equation for dx_circle
                let dx_circle_pupil = (pupil_radius * pupil_radius - rel_y_pupil * rel_y_pupil)
                    .sqrt()
                    .round() as i32;

                for x_off_pupil in -dx_circle_pupil..=dx_circle_pupil {
                    let x_pupil = column_x_on_screen + x_off_pupil;
                    if x_pupil >= 0
                        && (x_pupil as usize) < depth_buffer.len()
                        && corrected_dist <= depth_buffer[x_pupil as usize]
                    {
                        canvas.set_draw_color(Color::RGB(0, 0, 0));
                        let _ = canvas.draw_point((x_pupil, y_pupil)); // Pupil should be centered
                    }
                }
            }
        }
    }

    // --- Projectile Rendering ---
    // Iterate and draw each active projectile
    for projectile in active_projectiles.iter() {
        projectile.draw(canvas, player, screen_w, screen_h, fov, &depth_buffer);
    }

    // --- REMOVED: Old Shooting Visualization ---
    // The previous 'if player.is_shooting { ... }' block has been removed.
    // Projectile creation and updating should happen in your game's update loop,
    // not directly in the rendering function.
}

// Helper function to check line of sight between two points, avoiding walls
fn has_line_of_sight(map: &GameMap, from_x: f32, from_y: f32, to_x: f32, to_y: f32) -> bool {
    let dx = to_x - from_x;
    let dy = to_y - from_y;
    let distance = (dx * dx + dy * dy).sqrt();
    let steps = (distance / 0.1).ceil() as usize; // Take small steps

    for i in 0..steps {
        let t = i as f32 / steps as f32;
        let x = from_x + dx * t;
        let y = from_y + dy * t;
        let tx = x.floor() as usize;
        let ty = y.floor() as usize;

        // Check bounds
        if tx >= map.width.try_into().unwrap() || ty >= map.height.try_into().unwrap() {
            return false;
        }

        // Check if current step is inside a wall
        if map.is_wall(tx, ty) {
            return false; // Line of sight blocked by a wall
        }
    }

    true // No walls found between the two points
}
