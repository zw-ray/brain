//! 视觉转导器（LAWS §6.2）

use brain_constants::PhysicsConstants;
use brain_field::{Vec3, Wave};
use brain_transducer::Transducer;

/// 一帧视觉输入：行优先灰度，luma ∈ [0, 1]
#[derive(Clone, Debug)]
pub struct VisualInput {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<f32>,
}

/// 感受野网格 → 亮度 → 电场 / 化学场波动（LAWS §6.2）
///
/// 每个像素按空间位置分配不同递质类型（tonotopic mapping），
/// 使不同位置的笔画产生不同化学场"颜色"，增强输入可区分性。
#[derive(Debug)]
pub struct VisualTransducer {
    pub grid_width: u32,
    pub grid_height: u32,
    pub receptive_field_positions: Vec<Vec3>,
    /// 每个感受野点对应的递质类型（按空间位置着色）
    pub pixel_transmitter_types: Vec<usize>,
}

impl VisualTransducer {
    pub fn new(grid_width: u32, grid_height: u32, constants: &PhysicsConstants) -> Self {
        let n_pixels = (grid_width * grid_height) as usize;
        let mut positions = Vec::with_capacity(n_pixels);
        let mut pixel_types = Vec::with_capacity(n_pixels);
        let z = -constants.space_radius * 0.8;
        let extent = constants.space_radius * 0.8;
        let n_types = constants.n_transmitter_types;

        for iy in 0..grid_height {
            for ix in 0..grid_width {
                let fx = (ix as f32 / (grid_width - 1).max(1) as f32) * 2.0 - 1.0;
                let fy = (iy as f32 / (grid_height - 1).max(1) as f32) * 2.0 - 1.0;
                let pos = Vec3::new(fx * extent, fy * extent, z);
                positions.push(pos.clamp_to_sphere(constants.space_radius));

                // Tonotopic mapping: 按照空间位置分配递质类型
                // 将 5×5 网格映射到 n_types 种递质
                let idx = (iy * grid_width + ix) as usize;
                pixel_types.push(idx % n_types);
            }
        }

        Self {
            grid_width,
            grid_height,
            receptive_field_positions: positions,
            pixel_transmitter_types: pixel_types,
        }
    }
}

impl Transducer for VisualTransducer {
    type Input = VisualInput;

    fn transduce(
        &self,
        input: &Self::Input,
        origin_tick: u64,
        constants: &PhysicsConstants,
    ) -> Vec<Wave> {
        let width = input.width;
        let height = input.height;
        let pixels = &input.pixels;
        let mut waves = Vec::new();

        for (i, pos) in self.receptive_field_positions.iter().enumerate() {
            let gx = i as u32 % self.grid_width;
            let gy = i as u32 / self.grid_width;
            let px = (gx as f32 / self.grid_width as f32 * width as f32) as u32;
            let py = (gy as f32 / self.grid_height as f32 * height as f32) as u32;
            let pixel_idx = (py * width + px) as usize;

            let luma = pixels.get(pixel_idx).copied().unwrap_or(0.5);
            let amplitude = (2.0 * luma - 1.0) * constants.visual_current_scale;

            if amplitude.abs() < 1e-6 {
                continue;
            }

            waves.push(Wave::electrical(
                *pos,
                origin_tick,
                amplitude.abs(),
                if amplitude >= 0.0 { 1.0 } else { -1.0 },
                constants.wave_speed_electrical,
            ));

            waves.push(Wave::chemical(
                *pos,
                origin_tick,
                amplitude.abs() * 0.5,
                if amplitude >= 0.0 { 1.0 } else { -1.0 },
                constants.wave_speed_chemical,
                self.pixel_transmitter_types[i],
            ));
        }

        waves
    }
}
