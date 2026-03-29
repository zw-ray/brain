//! 相机系统 —— 轨道相机：四元数旋转、平移、滚轮缩放（均以鼠标位置为中心）

use glam::{DVec3, Mat3, Mat4, Quat, Vec2, Vec3, Vec4};

/// 轨道相机：围绕目标点旋转
pub struct Camera {
    /// 目标点（观察中心）
    pub target: Vec3,
    /// 距离目标的距离
    pub distance: f32,
    /// 相机姿态（单位四元数）
    pub orientation: Quat,
    /// 视野角（弧度）
    pub fov: f32,
    /// 宽高比
    pub aspect: f32,
    /// 近裁剪面
    pub near: f32,
    /// 远裁剪面
    pub far: f32,
}

impl Camera {
    pub fn new(distance: f32, aspect: f32) -> Self {
        let yaw: f32 = std::f32::consts::FRAC_PI_4;
        let pitch: f32 = 0.4;
        let eye = Vec3::new(
            distance * pitch.cos() * yaw.sin(),
            distance * pitch.sin(),
            distance * pitch.cos() * yaw.cos(),
        );
        let forward = (-eye).normalize();
        let right = forward.cross(Vec3::Y).normalize_or_zero();
        let up = right.cross(forward).normalize_or_zero();
        let orientation = Quat::from_mat3(&Mat3::from_cols(right, up, -forward)).normalize();

        Self {
            target: Vec3::ZERO,
            distance,
            orientation,
            fov: std::f32::consts::FRAC_PI_4,
            aspect,
            near: 0.1,
            far: 10000.0,
        }
    }

    /// 计算相机在世界空间中的位置
    pub fn eye_position(&self) -> Vec3 {
        self.target - self.forward() * self.distance
    }

    fn forward(&self) -> Vec3 {
        (self.orientation * -Vec3::Z).normalize_or_zero()
    }

    fn right(&self) -> Vec3 {
        (self.orientation * Vec3::X).normalize_or_zero()
    }

    fn up(&self) -> Vec3 {
        (self.orientation * Vec3::Y).normalize_or_zero()
    }

    fn view_matrix(&self) -> Mat4 {
        let eye = self.eye_position();
        Mat4::look_at_rh(eye, self.target, self.up())
    }

    fn projection_matrix(&self) -> Mat4 {
        // 贴近观察时自动收缩近裁剪面，避免细节在近距离被裁掉。
        let near = self.near.min((self.distance * 0.05).max(1e-5));
        Mat4::perspective_rh(self.fov, self.aspect, near, self.far)
    }

    fn ray_from_screen(&self, cursor: Vec2, viewport: Vec2) -> Option<(Vec3, Vec3)> {
        if viewport.x <= 1.0 || viewport.y <= 1.0 {
            return None;
        }

        let ndc_x = 2.0 * cursor.x / viewport.x - 1.0;
        let ndc_y = 1.0 - 2.0 * cursor.y / viewport.y;
        let inv_vp = (self.projection_matrix() * self.view_matrix()).inverse();

        let near4 = inv_vp * Vec4::new(ndc_x, ndc_y, -1.0, 1.0);
        let far4 = inv_vp * Vec4::new(ndc_x, ndc_y, 1.0, 1.0);
        if near4.w.abs() <= 1e-6 || far4.w.abs() <= 1e-6 {
            return None;
        }

        let near = near4.truncate() / near4.w;
        let far = far4.truncate() / far4.w;
        let dir = (far - near).normalize_or_zero();
        if dir.length_squared() <= 1e-10 {
            return None;
        }
        Some((near, dir))
    }

    fn focus_under_cursor(&self, cursor: Vec2, viewport: Vec2) -> Vec3 {
        let Some((ray_origin, ray_dir)) = self.ray_from_screen(cursor, viewport) else {
            return self.target;
        };

        let plane_p = self.target;
        let plane_n = self.forward();
        let denom = plane_n.dot(ray_dir);
        if denom.abs() <= 1e-6 {
            return self.target;
        }

        let t = plane_n.dot(plane_p - ray_origin) / denom;
        ray_origin + ray_dir * t
    }

    /// 计算 view-projection 矩阵
    pub fn view_proj(&self) -> Mat4 {
        self.projection_matrix() * self.view_matrix()
    }

    /// 鼠标拖拽旋转（四元数）；旋转中心为鼠标所在位置对应的焦点
    pub fn rotate(&mut self, dx: f32, dy: f32, cursor: Vec2, viewport: Vec2) {
        const SENS: f32 = 0.01;
        let pivot = self.focus_under_cursor(cursor, viewport);
        let qx = Quat::from_axis_angle(self.up(), -dx * SENS);
        let qy = Quat::from_axis_angle(self.right(), -dy * SENS);
        let q = (qx * qy).normalize();

        let eye = self.eye_position();
        let new_eye = pivot + q * (eye - pivot);
        let new_target = pivot + q * (self.target - pivot);

        self.orientation = (q * self.orientation).normalize();
        self.target = new_target;
        self.distance = (new_target - new_eye).length();
    }

    /// 在观察平面内平移目标点；保持鼠标下焦点随拖拽移动
    pub fn pan(&mut self, dx: f32, dy: f32, cursor: Vec2, viewport: Vec2) {
        let from = self.focus_under_cursor(cursor, viewport);
        let to = self.focus_under_cursor(cursor + Vec2::new(dx, dy), viewport);
        self.target += from - to;
    }

    /// 滚轮缩放（无上下限）；缩放中心为鼠标所在位置对应焦点
    pub fn zoom(&mut self, delta: f32, cursor: Vec2, viewport: Vec2) {
        let pivot = self.focus_under_cursor(cursor, viewport).as_dvec3();
        let factor = (-delta as f64 * 0.1_f64).exp();

        let eye = self.eye_position().as_dvec3();
        let target = self.target.as_dvec3();

        let new_eye: DVec3 = pivot + (eye - pivot) * factor;
        let new_target: DVec3 = pivot + (target - pivot) * factor;

        self.target = new_target.as_vec3();
        self.distance = (new_target - new_eye).length() as f32;
    }
}
