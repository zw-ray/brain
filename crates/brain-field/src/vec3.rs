//! 三维向量（LAWS §1.1）

use std::ops::{Add, Sub, Mul};

/// 三维空间坐标
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vec3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

impl Vec3 {
    /// 创建新向量
    pub fn new(x: f32, y: f32, z: f32) -> Self {
        Self { x, y, z }
    }

    /// 零向量
    pub fn zero() -> Self {
        Self { x: 0.0, y: 0.0, z: 0.0 }
    }

    /// 欧氏距离（LAWS §1.1）
    pub fn distance(&self, other: &Vec3) -> f32 {
        let dx = self.x - other.x;
        let dy = self.y - other.y;
        let dz = self.z - other.z;
        (dx * dx + dy * dy + dz * dz).sqrt()
    }

    /// 向量长度
    pub fn length(&self) -> f32 {
        (self.x * self.x + self.y * self.y + self.z * self.z).sqrt()
    }

    /// 向量长度的平方（避免开方，用于比较）
    pub fn length_squared(&self) -> f32 {
        self.x * self.x + self.y * self.y + self.z * self.z
    }

    /// 投影回球面（坐标超出球面时，LAWS §1.1）
    pub fn clamp_to_sphere(&self, radius: f32) -> Vec3 {
        let len = self.length();
        if len <= radius {
            *self
        } else {
            let scale = radius / len;
            Vec3 {
                x: self.x * scale,
                y: self.y * scale,
                z: self.z * scale,
            }
        }
    }

    /// 归一化
    pub fn normalized(&self) -> Vec3 {
        let len = self.length();
        if len < 1e-10 {
            Vec3::zero()
        } else {
            Vec3 {
                x: self.x / len,
                y: self.y / len,
                z: self.z / len,
            }
        }
    }
}

impl Add for Vec3 {
    type Output = Vec3;
    fn add(self, rhs: Vec3) -> Vec3 {
        Vec3 {
            x: self.x + rhs.x,
            y: self.y + rhs.y,
            z: self.z + rhs.z,
        }
    }
}

impl Sub for Vec3 {
    type Output = Vec3;
    fn sub(self, rhs: Vec3) -> Vec3 {
        Vec3 {
            x: self.x - rhs.x,
            y: self.y - rhs.y,
            z: self.z - rhs.z,
        }
    }
}

impl Mul<f32> for Vec3 {
    type Output = Vec3;
    fn mul(self, rhs: f32) -> Vec3 {
        Vec3 {
            x: self.x * rhs,
            y: self.y * rhs,
            z: self.z * rhs,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_distance() {
        let a = Vec3::new(0.0, 0.0, 0.0);
        let b = Vec3::new(3.0, 4.0, 0.0);
        assert!((a.distance(&b) - 5.0).abs() < 1e-6);
    }

    #[test]
    fn test_clamp_to_sphere() {
        let v = Vec3::new(10.0, 0.0, 0.0);
        let clamped = v.clamp_to_sphere(5.0);
        assert!((clamped.length() - 5.0).abs() < 1e-6);
    }

    #[test]
    fn test_clamp_inside_sphere() {
        let v = Vec3::new(1.0, 1.0, 1.0);
        let clamped = v.clamp_to_sphere(100.0);
        assert_eq!(v, clamped);
    }
}
