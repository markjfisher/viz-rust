use std::collections::HashSet;

use glam::{Mat4, Quat, Vec3};
use winit::keyboard::KeyCode;

pub struct Camera {
    pub position: Vec3,
    yaw: f32,
    pitch: f32,
    path_orientation: Option<Quat>,
    pub speed: f32,
    pub sensitivity: f32,
    pub fov_degrees: f32,
}

impl Default for Camera {
    fn default() -> Self {
        Self {
            position: Vec3::new(0.0, 7.0, 13.0),
            yaw: -std::f32::consts::FRAC_PI_2,
            pitch: -0.48,
            path_orientation: None,
            speed: 5.0,
            sensitivity: 0.002,
            fov_degrees: 55.0,
        }
    }
}

impl Camera {
    pub fn orientation(&self) -> Quat {
        self.path_orientation.unwrap_or_else(|| {
            Quat::from_mat4(&Mat4::look_to_rh(Vec3::ZERO, self.forward(), Vec3::Y).inverse())
        })
    }

    pub fn set_pose(&mut self, position: Vec3, orientation: Quat) {
        self.position = position;
        self.path_orientation = Some(orientation.normalize());
        let forward = orientation * -Vec3::Z;
        self.yaw = forward.z.atan2(forward.x);
        self.pitch = forward.y.clamp(-1.0, 1.0).asin().clamp(-1.55, 1.55);
    }

    pub fn free_flight(&mut self) {
        self.path_orientation = None;
    }

    fn forward(&self) -> Vec3 {
        if let Some(orientation) = self.path_orientation {
            return orientation * -Vec3::Z;
        }
        Vec3::new(
            self.yaw.cos() * self.pitch.cos(),
            self.pitch.sin(),
            self.yaw.sin() * self.pitch.cos(),
        )
    }

    pub fn look(&mut self, dx: f64, dy: f64) {
        self.free_flight();
        self.yaw = (self.yaw + dx as f32 * self.sensitivity).rem_euclid(std::f32::consts::TAU);
        self.pitch = (self.pitch - dy as f32 * self.sensitivity).clamp(-1.55, 1.55);
    }

    pub fn update(&mut self, keys: &HashSet<KeyCode>, dt: f32) {
        let axis = |positive, negative| {
            i32::from(keys.contains(&positive)) as f32 - i32::from(keys.contains(&negative)) as f32
        };
        let forward = self.forward();
        let right = forward.cross(Vec3::Y).normalize();
        let direction = forward * axis(KeyCode::KeyW, KeyCode::KeyS)
            + right * axis(KeyCode::KeyD, KeyCode::KeyA)
            + Vec3::Y * axis(KeyCode::KeyE, KeyCode::KeyQ);
        let boost = if keys.contains(&KeyCode::ShiftLeft) || keys.contains(&KeyCode::ShiftRight) {
            3.0
        } else {
            1.0
        };
        self.position += direction.normalize_or_zero() * self.speed * boost * dt;
    }

    pub fn frame_surface(&mut self, radius: f32, aspect: f32) {
        let vertical = self.fov_degrees.clamp(10.0, 175.0).to_radians() / 2.0;
        let horizontal = (vertical.tan() * aspect.max(0.01)).atan();
        let distance = radius * 1.1 / vertical.min(horizontal).sin();
        self.position = -self.forward() * distance;
    }

    pub fn view_depth(&self, point: Vec3) -> f32 {
        (point - self.position).dot(self.forward())
    }

    pub fn view_projection(&self, aspect: f32) -> Mat4 {
        // glam's RH perspective uses WebGPU's 0..1 depth range.
        Mat4::perspective_rh(
            self.fov_degrees.clamp(10.0, 175.0).to_radians(),
            aspect,
            0.005,
            500.0,
        ) * Mat4::look_to_rh(
            self.position,
            self.forward(),
            self.path_orientation.map_or(Vec3::Y, |q| q * Vec3::Y),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fov_extremes_project_and_frame_surface_at_different_aspects() {
        for fov_degrees in [10.0, 55.0, 120.0, 175.0] {
            for aspect in [0.5, 1.0, 2.0] {
                let mut camera = Camera {
                    fov_degrees,
                    ..Default::default()
                };
                camera.frame_surface(5.0, aspect);
                let projection = camera.view_projection(aspect);
                assert!(projection.is_finite());
                for axis in [Vec3::X, Vec3::Y, Vec3::Z, -Vec3::X, -Vec3::Y, -Vec3::Z] {
                    let clip = projection.project_point3(axis * 5.0);
                    assert!(clip.x.abs() <= 1.0 && clip.y.abs() <= 1.0);
                    assert!((0.0..=1.0).contains(&clip.z));
                }
            }
        }
    }

    #[test]
    fn diagonal_movement_has_the_same_speed() {
        let mut straight = Camera::default();
        let mut diagonal = Camera::default();
        let origin = straight.position;
        straight.update(&HashSet::from([KeyCode::KeyW]), 0.1);
        diagonal.update(&HashSet::from([KeyCode::KeyW, KeyCode::KeyD]), 0.1);
        assert!(
            ((straight.position - origin).length() - (diagonal.position - origin).length()).abs()
                < 1e-5
        );
    }

    #[test]
    fn looking_straight_up_cannot_make_the_view_singular() {
        let mut camera = Camera::default();
        camera.look(100.0, -1e9);
        assert!(camera.view_projection(1.5).is_finite());
        assert!(camera.forward().y > 0.99);
    }
}
