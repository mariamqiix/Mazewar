use sdl2::pixels::Color;
use sdl2::rect::Rect;
use sdl2::render::Canvas;
use sdl2::video::Window;

use crate::game::map::GameMap;
use crate::game::player::Player;


pub fn render_scene(
    canvas: &mut Canvas<Window>,
    map: &GameMap,
    player: &Player,
    players: Vec<Player>,
) {
    let (screen_w, screen_h) = canvas.output_size().unwrap();
    let max_depth = 5.0;
    let mut depth_buffer = vec![max_depth; screen_w as usize];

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

        while dist < max_depth {
            let test_x = (px + ray_dir_x * dist) as i32;
            let test_y = (py + ray_dir_y * dist) as i32;

            if test_x < 0 || test_y < 0 || test_x >= map.width as i32 || test_y >= map.height as i32
            {
                break;
            }

            if map.is_wall(test_x as usize, test_y as usize) {
                let corrected_dist = (dist * (ray_angle - pa).cos().abs()).max(0.0001);
                let wall_height = (screen_h as f32 / corrected_dist).round() as u32;

                let shade =
                    ((255.0 / (1.0 + corrected_dist * corrected_dist * 0.1)).min(255.0)) as u8;

                canvas.set_draw_color(Color::RGB(shade, shade, shade));
                let _ = canvas.fill_rect(Rect::new(
                    ray as i32,
                    (screen_h / 2).saturating_sub(wall_height / 2) as i32,
                    1,
                    wall_height,
                ));

                canvas.set_draw_color(Color::RGB(30, 30, 30));
                let _ = canvas.fill_rect(Rect::new(
                    ray as i32,
                    0,
                    1,
                    (screen_h / 2).saturating_sub(wall_height / 2),
                ));

                canvas.set_draw_color(Color::RGB(50, 50, 50));
                let _ = canvas.fill_rect(Rect::new(
                    ray as i32,
                    (screen_h / 2 + wall_height / 2) as i32,
                    1,
                    screen_h.saturating_sub(screen_h / 2 + wall_height / 2),
                ));

                depth_buffer[ray] = corrected_dist;
                break;
            }

            dist += 0.02;
        }
    }

    for p in &players {
        if p.name == player.name || !p.alive {
            continue;
        }
        let dx = p.x + 0.5 - px;
        let dy = p.y + 0.5 - py;
        let distance = (dx * dx + dy * dy).sqrt();

        let angle_to_player = dy.atan2(dx);
        let angle_diff = (angle_to_player - pa + std::f32::consts::PI * 3.0)
            % (2.0 * std::f32::consts::PI)
            - std::f32::consts::PI;

        // Field of view check
        if angle_diff.abs() > fov / 2.0 {
            continue;
        }

        // Line of sight check
        let to_x = p.x + 0.5;
        let to_y = p.y + 0.5;
        if !has_line_of_sight(map, px, py, to_x, to_y) {
            continue;
        }

        let relative_angle = angle_diff;
        let screen_x = ((relative_angle + fov / 2.0) / fov * screen_w as f32) as i32;

        let corrected_dist = (distance * relative_angle.cos().abs()).max(0.0001);
        let sprite_height = (screen_h as f32 / corrected_dist).round() as u32;
        let sprite_y = (screen_h / 2).saturating_sub(sprite_height / 2) as i32;

        // === CIRCULAR EYE DRAWING ===
        let eye_radius = (sprite_height as f32 / 2.5).max(4.0); // radius of circle eye
        let eye_center_x = screen_x;
        let eye_center_y = screen_h as i32 / 2;

        // for dx in -(eye_radius as i32)..=(eye_radius as i32) {
        //     let x_offset = dx as f32;
        //     if x_offset.abs() > eye_radius {
        //         continue;
        //     }

        //     // Circle profile: vertical half-height at this x
        //     let vertical_half = (eye_radius.powi(2) - x_offset.powi(2)).sqrt();

        //     let column_x = eye_center_x + dx;
        //     if column_x < 0 || column_x >= screen_w as i32 {
        //         continue;
        //     }

        //     // Compute vertical top & height
        //     let column_height = (vertical_half * 2.0) as u32;
        //     let column_top = eye_center_y - vertical_half as i32;

        //     // Shadow brightness from center to edge
        //     let brightness = ((1.0 - (x_offset.abs() / eye_radius)) * 255.0) as u8;

        //     // === Eye Layers from back to front ===

        //     canvas.set_draw_color(Color::RGB(0, 0, 0));
        //     let _ = canvas.fill_rect(Rect::new(column_x, column_top, 1, column_height));

        //     canvas.set_draw_color(Color::RGB(brightness, brightness, brightness));
        //     let sclera_height = column_height / 2;
        //     let sclera_top = column_top + (column_height as i32 / 4);
        //     let _ = canvas.fill_rect(Rect::new(column_x, sclera_top, 1, sclera_height));

        //     // // 3. Iris (purple)
        //     // canvas.set_draw_color(Color::RGB(
        //     //     (brightness as f32 * 0.5) as u8,
        //     //     (brightness as f32 * 0.3) as u8,
        //     //     brightness,
        //     // ));
        //     // let iris_height = column_height / 3;
        //     // let iris_top = column_top + (column_height as i32 / 2) - (iris_height as i32 / 2);
        //     // let _ = canvas.fill_rect(Rect::new(column_x, iris_top, 1, iris_height));

        //     // // 4. Pupil (black)
        //     // let pupil_height = column_height / 6;
        //     // let pupil_top = column_top + (column_height as i32 / 2) - (pupil_height as i32 / 2);
        //     // canvas.set_draw_color(Color::RGB(0, 0, 0));
        //     // let _ = canvas.fill_rect(Rect::new(column_x, pupil_top, 1, pupil_height));
        //     // 3. Iris (purple)
        //     canvas.set_draw_color(Color::RGB(
        //         (brightness as f32 * 0.5) as u8,
        //         (brightness as f32 * 0.3) as u8,
        //         brightness,
        //     ));
        //     let iris_height = column_height / 3;
        //     let iris_top = column_top + (column_height as i32 / 2) - (iris_height as i32 / 2);

        //     for dy in 0..iris_height as i32 {
        //         let y = iris_top + dy;
        //         let radius = iris_height as f32 / 2.0;
        //         let rel_y = dy as f32 - radius;
        //         let dx = (radius * radius - rel_y * rel_y).sqrt().round() as i32;

        //         for x_offset in -dx..=dx {
        //             let x = column_x + x_offset;
        //             if x >= 0 {
        //                 canvas.set_draw_color(Color::RGB(
        //                     (brightness as f32 * 0.5) as u8,
        //                     (brightness as f32 * 0.3) as u8,
        //                     brightness,
        //                 ));
        //                 let _ = canvas.draw_point((x, y));
        //             }
        //         }
        //     }

        //     let pupil_height = column_height / 6;
        //     let pupil_top = column_top + (column_height as i32 / 2) - (pupil_height as i32 / 2);

        //     for dy in 0..pupil_height as i32 {
        //         let y = pupil_top + dy;
        //         let radius = pupil_height as f32 / 2.0;
        //         let rel_y = dy as f32 - radius;
        //         let dx = (radius * radius - rel_y * rel_y).sqrt().round() as i32;

        //         for x_offset in -dx..=dx {
        //             let x = column_x + x_offset;
        //             if x >= 0 {
        //                 canvas.set_draw_color(Color::RGB(0, 0, 0));
        //                 let _ = canvas.draw_point((x, y));
        //             }
        //         }
        //     }
        // }
        for dx in -(eye_radius as i32)..=(eye_radius as i32) {
            let x_offset = dx as f32;
            if x_offset.abs() > eye_radius {
                continue;
            }

            let column_x = screen_x + dx;
            if column_x < 0 || column_x >= screen_w as i32 {
                continue;
            }

            let vertical_half = (eye_radius.powi(2) - x_offset.powi(2)).sqrt();
            let column_height = (vertical_half * 2.0) as u32;
            let column_top = eye_center_y - vertical_half as i32;

            let corrected_dist = (distance * (x_offset / eye_radius).cos()).abs().max(0.0001);

            let ray_index = column_x as usize;
            if ray_index >= depth_buffer.len() || corrected_dist > depth_buffer[ray_index] {
                continue; 
            }

            let brightness = ((1.0 - (x_offset.abs() / eye_radius)) * 255.0) as u8;

            canvas.set_draw_color(Color::RGB(0, 0, 0));
            let _ = canvas.fill_rect(Rect::new(column_x, column_top, 1, column_height));

            canvas.set_draw_color(Color::RGB(brightness, brightness, brightness));
            let sclera_height = column_height / 2;
            let sclera_top = column_top + (column_height as i32 / 4);
            let _ = canvas.fill_rect(Rect::new(column_x, sclera_top, 1, sclera_height));

            canvas.set_draw_color(Color::RGB(
                (brightness as f32 * 0.5) as u8,
                (brightness as f32 * 0.3) as u8,
                brightness,
            ));
            let iris_height = column_height / 6;
            let iris_top = column_top + (column_height as i32 / 2) - (iris_height as i32 / 2);

            for dy in 0..iris_height as i32 {
                let y = iris_top + dy;
                let radius = iris_height as f32 / 2.0;
                let rel_y = dy as f32 - radius;
                let dx_circle = (radius * radius - (2 as f32)*(rel_y * rel_y)).sqrt().round() as i32;

                for x_off in -dx_circle..=dx_circle {
                    let x = column_x + x_off;
                    if x >= 0 && (x as usize) < depth_buffer.len()
                        && corrected_dist <= depth_buffer[x as usize]
                    {
                        canvas.set_draw_color(Color::RGB(
                            (brightness as f32 * 0.5) as u8,
                            (brightness as f32 * 0.3) as u8,
                            brightness,
                        ));
                        let _ = canvas.draw_point((x, y));
                    }
                }
            }

            let pupil_height = column_height / 6;
            let pupil_top = column_top + (column_height as i32 / 2) - (pupil_height as i32 / 2);

            for dy in 0..pupil_height as i32 {
                let y = pupil_top + dy;
                let radius = pupil_height as f32 / 2.0;
                let rel_y = dy as f32 - radius;
                let dx_circle = (radius * radius - (2 as f32)*(rel_y * rel_y)).sqrt().round() as i32;

                for x_off in -dx_circle..=dx_circle {
                    let x = column_x + x_off;
                    if x >= 0 && (x as usize) < depth_buffer.len()
                        && corrected_dist <= depth_buffer[x as usize]
                    {
                        canvas.set_draw_color(Color::RGB(0, 0, 0));
                        let _ = canvas.draw_point((x-10, y));
                    }
                }
            }
        }
    }
}

fn has_line_of_sight(map: &GameMap, from_x: f32, from_y: f32, to_x: f32, to_y: f32) -> bool {
    let dx = to_x - from_x;
    let dy = to_y - from_y;
    let distance = (dx * dx + dy * dy).sqrt();
    let steps = (distance / 0.1).ceil() as usize;

    for i in 0..steps {
        let t = i as f32 / steps as f32;
        let x = from_x + dx * t;
        let y = from_y + dy * t;
        let tx = x.floor() as usize;
        let ty = y.floor() as usize;

        if tx >= map.width.try_into().unwrap() || ty >= map.height.try_into().unwrap() {
            return false;
        }

        if map.is_wall(tx, ty) {
            return false;
        }
    }

    true
}
