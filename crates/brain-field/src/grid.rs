//! 空间网格——Phase 1 均匀网格实现（LAWS §1.1）
//!
//! 将球体空间离散化为均匀的三维网格。
//! 每个网格点存储该位置的场值。
//! 后续可迁移到八叉树优化性能。

use crate::Vec3;
use rand::Rng;

/// 均匀空间网格
///
/// 将 [-radius, radius]³ 的立方体空间离散化为均匀网格，
/// 球体外的网格点不参与计算。
pub struct SpatialGrid {
    /// 球体半径
    radius: f32,
    /// 网格间距
    spacing: f32,
    /// 每个轴上的网格点数
    size: usize,
    /// 场值数据（三维数组展平为一维）
    /// 索引 = z * size * size + y * size + x
    data: Vec<f32>,
}

impl SpatialGrid {
    /// 创建新的空间网格
    pub fn new(radius: f32, spacing: f32) -> Self {
        let size = ((2.0 * radius / spacing).ceil() as usize).max(1);
        let total = size * size * size;
        SpatialGrid {
            radius,
            spacing,
            size,
            data: vec![0.0; total],
        }
    }

    /// 将世界坐标转换为网格索引
    fn world_to_grid(&self, pos: &Vec3) -> Option<(usize, usize, usize)> {
        let fx = (pos.x + self.radius) / self.spacing;
        let fy = (pos.y + self.radius) / self.spacing;
        let fz = (pos.z + self.radius) / self.spacing;

        let ix = fx as isize;
        let iy = fy as isize;
        let iz = fz as isize;

        let s = self.size as isize;
        if ix >= 0 && ix < s && iy >= 0 && iy < s && iz >= 0 && iz < s {
            Some((ix as usize, iy as usize, iz as usize))
        } else {
            None
        }
    }

    /// 将网格索引转换为世界坐标（网格中心）
    fn grid_to_world(&self, ix: usize, iy: usize, iz: usize) -> Vec3 {
        Vec3::new(
            ix as f32 * self.spacing - self.radius + self.spacing * 0.5,
            iy as f32 * self.spacing - self.radius + self.spacing * 0.5,
            iz as f32 * self.spacing - self.radius + self.spacing * 0.5,
        )
    }

    /// 三维索引转一维
    fn index(&self, ix: usize, iy: usize, iz: usize) -> usize {
        iz * self.size * self.size + iy * self.size + ix
    }

    /// 查询某位置的场值（三线性插值）
    pub fn value_at(&self, pos: &Vec3) -> f32 {
        // 简化实现：最近邻查询
        if let Some((ix, iy, iz)) = self.world_to_grid(pos) {
            self.data[self.index(ix, iy, iz)]
        } else {
            0.0
        }
    }

    /// 查询某位置的场梯度（6 邻域中心差分）（LAWS §4.3 趋化）
    ///
    /// 返回 ∇f = (∂f/∂x, ∂f/∂y, ∂f/∂z)，使用有限差分 (f(x+h)-f(x-h))/(2h)。
    /// 边界或球外采样点退化为当前值（零梯度贡献）。
    pub fn gradient_at(&self, pos: &Vec3) -> Vec3 {
        let h = self.spacing;
        let center = self.value_at(pos);

        let sample = |offset: Vec3| -> f32 {
            let p = *pos + offset;
            if let Some((ix, iy, iz)) = self.world_to_grid(&p) {
                self.data[self.index(ix, iy, iz)]
            } else {
                center // 球外退化为中心值→该分量梯度为 0
            }
        };

        let inv_2h = 1.0 / (2.0 * h);
        Vec3::new(
            (sample(Vec3::new(h, 0.0, 0.0)) - sample(Vec3::new(-h, 0.0, 0.0))) * inv_2h,
            (sample(Vec3::new(0.0, h, 0.0)) - sample(Vec3::new(0.0, -h, 0.0))) * inv_2h,
            (sample(Vec3::new(0.0, 0.0, h)) - sample(Vec3::new(0.0, 0.0, -h))) * inv_2h,
        )
    }

    /// 在某位置设置场值
    pub fn set_at(&mut self, pos: &Vec3, value: f32) {
        if let Some((ix, iy, iz)) = self.world_to_grid(pos) {
            let idx = self.index(ix, iy, iz);
            self.data[idx] = value;
        }
    }

    /// 在某位置累加场值
    pub fn add_at(&mut self, pos: &Vec3, value: f32) {
        if let Some((ix, iy, iz)) = self.world_to_grid(pos) {
            let idx = self.index(ix, iy, iz);
            self.data[idx] += value;
        }
    }

    /// 场吸收——在指定位置衰减场值（LAWS §2.3.1 Beer-Lambert 离散化）
    /// field *= (1 - rate)
    pub fn dampen_at(&mut self, pos: &Vec3, rate: f32) {
        if let Some((ix, iy, iz)) = self.world_to_grid(pos) {
            let idx = self.index(ix, iy, iz);
            self.data[idx] *= 1.0 - rate;
        }
    }

    /// 时间衰减——所有网格点乘以衰减系数（LAWS §2.2）
    pub fn decay(&mut self, decay_rate: f32) {
        for v in &mut self.data {
            *v *= decay_rate;
        }
    }

    /// 扩散——离散拉普拉斯算子近似（LAWS §2.2）
    /// diffusion = DIFFUSION_RATE × (邻域均值 - 当前值)
    pub fn diffuse(&mut self, diffusion_rate: f32) {
        if diffusion_rate <= 0.0 {
            return;
        }
        let s = self.size;
        let old = self.data.clone();

        for iz in 0..s {
            for iy in 0..s {
                for ix in 0..s {
                    let center = self.grid_to_world(ix, iy, iz);
                    // 球体外的点跳过
                    if center.length() > self.radius {
                        continue;
                    }

                    let idx = self.index(ix, iy, iz);
                    let current = old[idx];

                    // 6 个邻居的均值
                    let mut neighbor_sum = 0.0;
                    let mut neighbor_count = 0;

                    let neighbors: [(isize, isize, isize); 6] = [
                        (-1, 0, 0),
                        (1, 0, 0),
                        (0, -1, 0),
                        (0, 1, 0),
                        (0, 0, -1),
                        (0, 0, 1),
                    ];

                    for (dx, dy, dz) in &neighbors {
                        let nx = ix as isize + dx;
                        let ny = iy as isize + dy;
                        let nz = iz as isize + dz;
                        if nx >= 0
                            && nx < s as isize
                            && ny >= 0
                            && ny < s as isize
                            && nz >= 0
                            && nz < s as isize
                        {
                            let nidx = self.index(nx as usize, ny as usize, nz as usize);
                            neighbor_sum += old[nidx];
                            neighbor_count += 1;
                        }
                    }

                    if neighbor_count > 0 {
                        let neighbor_avg = neighbor_sum / neighbor_count as f32;
                        self.data[idx] = current + diffusion_rate * (neighbor_avg - current);
                    }
                }
            }
        }
    }

    /// 应用波前对场的贡献（LAWS §1.2）
    ///
    /// 波前在 [r_inner, r_outer] 环形区域内的网格点上叠加衰减后的振幅
    pub fn apply_wave_front(
        &mut self,
        origin: &Vec3,
        r_inner: f32,
        r_outer: f32,
        amplitude: f32,
        spatial_decay_rate: f32,
    ) {
        let s = self.size;
        // 优化：只遍历波前可能影响的区域
        let max_r = r_outer;
        let min_grid = ((origin.x - max_r + self.radius) / self.spacing)
            .floor()
            .max(0.0) as usize;
        let max_grid_x = ((origin.x + max_r + self.radius) / self.spacing)
            .ceil()
            .min(s as f32) as usize;
        let min_grid_y = ((origin.y - max_r + self.radius) / self.spacing)
            .floor()
            .max(0.0) as usize;
        let max_grid_y = ((origin.y + max_r + self.radius) / self.spacing)
            .ceil()
            .min(s as f32) as usize;
        let min_grid_z = ((origin.z - max_r + self.radius) / self.spacing)
            .floor()
            .max(0.0) as usize;
        let max_grid_z = ((origin.z + max_r + self.radius) / self.spacing)
            .ceil()
            .min(s as f32) as usize;

        for iz in min_grid_z..max_grid_z {
            for iy in min_grid_y..max_grid_y {
                for ix in min_grid..max_grid_x {
                    let pos = self.grid_to_world(ix, iy, iz);
                    // 球体外跳过
                    if pos.length() > self.radius {
                        continue;
                    }

                    let dist = origin.distance(&pos);
                    // 波前环形区域
                    if dist >= r_inner && dist < r_outer {
                        // 振幅随距离衰减：几何扩散 1/(1+r) × 介质吸收 exp(-r×α)（LAWS §1.2.1）
                        let decayed = amplitude / (1.0 + dist) * (-dist * spatial_decay_rate).exp();
                        let idx = self.index(ix, iy, iz);
                        self.data[idx] += decayed;
                    }
                }
            }
        }
    }

    /// 添加随机噪声（LAWS §8 初始场噪声）
    pub fn add_noise(&mut self, amplitude: f32, rng: &mut impl Rng) {
        let s = self.size;
        for iz in 0..s {
            for iy in 0..s {
                for ix in 0..s {
                    let pos = self.grid_to_world(ix, iy, iz);
                    if pos.length() <= self.radius {
                        let idx = self.index(ix, iy, iz);
                        // 均匀分布 [-amplitude, amplitude]
                        self.data[idx] += rng.gen_range(-amplitude..amplitude);
                    }
                }
            }
        }
    }

    /// 获取网格大小
    pub fn grid_size(&self) -> usize {
        self.size
    }

    /// 获取球体半径
    pub fn radius(&self) -> f32 {
        self.radius
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_grid_creation() {
        let grid = SpatialGrid::new(100.0, 10.0);
        assert!(grid.grid_size() > 0);
    }

    #[test]
    fn test_set_and_get() {
        let mut grid = SpatialGrid::new(100.0, 10.0);
        let pos = Vec3::new(0.0, 0.0, 0.0);
        grid.set_at(&pos, 1.5);
        assert!((grid.value_at(&pos) - 1.5).abs() < 1e-6);
    }

    #[test]
    fn test_decay() {
        let mut grid = SpatialGrid::new(100.0, 10.0);
        let pos = Vec3::new(0.0, 0.0, 0.0);
        grid.set_at(&pos, 1.0);
        grid.decay(0.5);
        assert!((grid.value_at(&pos) - 0.5).abs() < 1e-6);
    }
}
