//! 5×5 数字图样——外部刺激的初始编码（CONSTRAINTS §四：初始条件）
//!
//! 笔画 / 背景亮度对应 LAWS §6.2：`luma = 0.5` → 转导后该感受野点无有效波动。

use rand::Rng;

/// 感受野边长
pub const DIGIT_GRID: u32 = 5;

pub const LUMA_BACKGROUND: f32 = 0.5;
pub const LUMA_INK: f32 = 1.0;

/// 数字 `0..=9` 行优先 5×5 亮度；非法数字为全背景。
pub fn digit_luma_row_major(digit: u8) -> [f32; 25] {
    let pat = match digit {
        0 => P0,
        1 => P1,
        2 => P2,
        3 => P3,
        4 => P4,
        5 => P5,
        6 => P6,
        7 => P7,
        8 => P8,
        9 => P9,
        _ => [0u8; 25],
    };
    let mut out = [LUMA_BACKGROUND; 25];
    for i in 0..25 {
        if pat[i] != 0 {
            out[i] = LUMA_INK;
        }
    }
    out
}

pub fn perturb_pixels_additive_uniform(pixels: &mut [f32], rng: &mut impl Rng, half_amplitude: f32) {
    if half_amplitude <= 0.0 {
        return;
    }
    for p in pixels.iter_mut() {
        let n = rng.gen_range(-half_amplitude..half_amplitude);
        *p = (*p + n).clamp(0.0, 1.0);
    }
}

const P0: [u8; 25] = [
    1, 1, 1, 1, 1,
    1, 0, 0, 0, 1,
    1, 0, 0, 0, 1,
    1, 0, 0, 0, 1,
    1, 1, 1, 1, 1,
];

const P1: [u8; 25] = [
    0, 0, 1, 0, 0,
    0, 1, 1, 0, 0,
    0, 0, 1, 0, 0,
    0, 0, 1, 0, 0,
    0, 1, 1, 1, 0,
];

const P2: [u8; 25] = [
    1, 1, 1, 1, 1,
    0, 0, 0, 0, 1,
    1, 1, 1, 1, 1,
    1, 0, 0, 0, 0,
    1, 1, 1, 1, 1,
];

const P3: [u8; 25] = [
    1, 1, 1, 1, 1,
    0, 0, 0, 0, 1,
    0, 1, 1, 1, 1,
    0, 0, 0, 0, 1,
    1, 1, 1, 1, 1,
];

const P4: [u8; 25] = [
    1, 0, 0, 0, 1,
    1, 0, 0, 0, 1,
    1, 1, 1, 1, 1,
    0, 0, 0, 0, 1,
    0, 0, 0, 0, 1,
];

const P5: [u8; 25] = [
    1, 1, 1, 1, 1,
    1, 0, 0, 0, 0,
    1, 1, 1, 1, 1,
    0, 0, 0, 0, 1,
    1, 1, 1, 1, 1,
];

const P6: [u8; 25] = [
    0, 1, 1, 1, 1,
    1, 0, 0, 0, 0,
    1, 1, 1, 1, 1,
    1, 0, 0, 0, 1,
    1, 1, 1, 1, 1,
];

const P7: [u8; 25] = [
    1, 1, 1, 1, 1,
    0, 0, 0, 0, 1,
    0, 0, 0, 1, 0,
    0, 0, 1, 0, 0,
    0, 1, 0, 0, 0,
];

const P8: [u8; 25] = [
    1, 1, 1, 1, 1,
    1, 0, 0, 0, 1,
    1, 1, 1, 1, 1,
    1, 0, 0, 0, 1,
    1, 1, 1, 1, 1,
];

const P9: [u8; 25] = [
    1, 1, 1, 1, 1,
    1, 0, 0, 0, 1,
    1, 1, 1, 1, 1,
    0, 0, 0, 0, 1,
    1, 1, 1, 1, 1,
];

#[cfg(test)]
mod tests {
    use super::*;
    use rand::SeedableRng;
    use rand_chacha::ChaCha8Rng;

    #[test]
    fn grid_size() {
        assert_eq!(DIGIT_GRID * DIGIT_GRID, 25);
    }

    #[test]
    fn digit_8_has_ink() {
        let p = digit_luma_row_major(8);
        assert!(p.iter().any(|&x| x > LUMA_BACKGROUND));
    }

    #[test]
    fn additive_noise_clamped() {
        let mut p = digit_luma_row_major(0);
        let mut rng = ChaCha8Rng::seed_from_u64(1);
        perturb_pixels_additive_uniform(&mut p, &mut rng, 0.5);
        assert!(p.iter().all(|&x| (0.0..=1.0).contains(&x)));
    }
}
