use sdl2::pixels::Color;
use sdl2::rect::Rect;
use sdl2::render::Canvas;
use sdl2::video::Window;

use crate::game::map::GameMap;
use crate::game::player::Player;

pub fn render_scene(canvas: &mut Canvas<Window>, map: &GameMap, player: &Player) {
    let (screen_w, screen_h) = canvas.output_size().unwrap();
    let fov = std::f32::consts::FRAC_PI_2; // 90 degrees
    let num_rays = screen_w as usize;
    let angle_step = fov / num_rays as f32;
    let max_depth = 20.0;

    let px = player.x as f32 + 0.5;
    let py = player.y as f32 + 0.5;
    let pa = player.rotation;

    for ray in 0..num_rays {
        let ray_angle = pa - fov / 2.0 + ray as f32 * angle_step;
        let ray_dir_x = ray_angle.cos();
        let ray_dir_y = ray_angle.sin();

        let mut dist = 0.0;
        let mut hit = false;

        while dist < max_depth {
            let test_x = (px + ray_dir_x * dist) as i32;
            let test_y = (py + ray_dir_y * dist) as i32;
            if test_x < 0 || test_y < 0 || test_x >= map.width as i32 || test_y >= map.height as i32 {
                break;
            }

            if map.is_wall(test_x as usize, test_y as usize) {
                hit = true;
                break;
            }

            dist += 0.02;
        }

        if hit {
            // Fish-eye correction with safe fallback
            let corrected_dist: f32 = {
                let value = dist * (ray_angle - pa).cos().abs();
                if value < 0.0001 { 0.0001 } else { value }
            };

            // Wall height calculation
            let wall_height: u32 = (screen_h as f32 / corrected_dist).round() as u32;

            // Shading logic
            let shade: u8 = ((255.0f32 / (1.0f32 + corrected_dist * corrected_dist * 0.1f32)).min(255.0f32)) as u8;

            // Wall column
            let wall_rect = Rect::new(
                ray as i32,
                (screen_h / 2).saturating_sub(wall_height / 2) as i32,
                1,
                wall_height,
            );
            canvas.set_draw_color(Color::RGB(shade, shade, shade));
            let _ = canvas.fill_rect(wall_rect);

            // Optional ceiling (above wall)
            let ceiling_rect = Rect::new(
                ray as i32,
                0,
                1,
                (screen_h / 2).saturating_sub(wall_height / 2),
            );
            canvas.set_draw_color(Color::RGB(30, 30, 30));
            let _ = canvas.fill_rect(ceiling_rect);

            // Optional floor (below wall)
            let floor_rect = Rect::new(
                ray as i32,
                (screen_h / 2 + wall_height / 2) as i32,
                1,
                (screen_h as u32).saturating_sub(screen_h / 2 + wall_height / 2),
            );
            canvas.set_draw_color(Color::RGB(50, 50, 50));
            let _ = canvas.fill_rect(floor_rect);
        }
    }
}
