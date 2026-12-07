//! Camera routes are independent of simulation ticks and board resolution.
use crate::{camera::Camera, surface::Surface};
use glam::{Mat3, Quat, Vec3};

#[derive(Clone, Copy, Debug)]
pub struct CameraPose {
    pub position: Vec3,
    pub orientation: Quat,
}
impl CameraPose {
    fn capture(camera: &Camera) -> Self {
        Self {
            position: camera.position,
            orientation: camera.orientation(),
        }
    }
    fn looking(position: Vec3, forward: Vec3, up: Vec3) -> Self {
        let forward = forward.normalize();
        let mut right = forward.cross(up).normalize_or_zero();
        if right.length_squared() < 0.5 {
            let axis = if forward.y.abs() < 0.9 {
                Vec3::Y
            } else {
                Vec3::X
            };
            right = forward.cross(axis).normalize();
        }
        let up = right.cross(forward);
        Self {
            position,
            orientation: Quat::from_mat3(&Mat3::from_cols(right, up, -forward)).normalize(),
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Route {
    Surface,
    Keyframes,
}

pub struct CameraPath {
    route: Route,
    pub playing: bool,
    engaged: bool,
    pub progress: f32,
    pub duration: f32,
    pub looping: bool,
    look_ahead: f32,
    reverse: bool,
    roll: f32,
    keyframes: Vec<CameraPose>,
}
impl Default for CameraPath {
    fn default() -> Self {
        Self {
            route: Route::Surface,
            playing: false,
            engaged: false,
            progress: 0.0,
            duration: 30.0,
            looping: true,
            look_ahead: 0.5,
            reverse: false,
            roll: 0.0,
            keyframes: Vec::new(),
        }
    }
}
impl CameraPath {
    pub fn play(&mut self) {
        self.playing = true;
        self.engaged = true;
        if self.progress >= 1.0 {
            self.progress = 0.0;
        }
    }

    pub fn stop(&mut self) {
        self.playing = false;
        self.engaged = false;
    }

    pub fn sample(&self, surface: Option<&Surface>) -> Option<CameraPose> {
        match self.route {
            Route::Surface => {
                let surface = surface?;
                let direction = if self.reverse { -1.0 } else { 1.0 };
                let u = if self.reverse {
                    1.0 - self.progress
                } else {
                    self.progress
                };
                let frame = surface.camera_frame(u)?;
                let target = surface.camera_frame(u + direction * self.look_ahead / 100.0)?;
                let delta = target.center - frame.center;
                let forward = if delta.length_squared() > 1e-10 {
                    delta.normalize()
                } else {
                    frame.tangent * direction
                };
                let up =
                    Quat::from_axis_angle(frame.tangent, self.roll.to_radians()) * frame.normal;
                Some(CameraPose::looking(frame.center, forward, up))
            }
            Route::Keyframes => {
                if self.keyframes.len() < 2 {
                    return None;
                }
                let segments = if self.looping {
                    self.keyframes.len()
                } else {
                    self.keyframes.len() - 1
                };
                let t = self.progress.clamp(0.0, 1.0) * segments as f32;
                let index = (t as usize).min(segments - 1);
                let fraction = (t - index as f32).clamp(0.0, 1.0);
                // Ease at captured stops; quaternion interpolation preserves roll.
                let blend = fraction * fraction * (3.0 - 2.0 * fraction);
                let a = self.keyframes[index];
                let b = self.keyframes[(index + 1) % self.keyframes.len()];
                Some(CameraPose {
                    position: a.position.lerp(b.position, blend),
                    orientation: a.orientation.slerp(b.orientation, blend).normalize(),
                })
            }
        }
    }

    pub fn update(&mut self, dt: f32, surface: Option<&Surface>, camera: &mut Camera) {
        if !self.engaged {
            return;
        }
        if self.sample(surface).is_none() {
            self.stop();
            return;
        }
        if self.playing {
            self.progress += dt.max(0.0) / self.duration.max(0.1);
            if self.progress >= 1.0 {
                if self.looping {
                    self.progress = self.progress.rem_euclid(1.0);
                } else {
                    self.progress = 1.0;
                    self.playing = false;
                }
            }
        }
        if let Some(pose) = self.sample(surface) {
            camera.set_pose(pose.position, pose.orientation);
        }
    }

    pub fn controls(&mut self, ui: &mut egui::Ui, surface: Option<&Surface>, camera: &mut Camera) {
        let previous = self.route;
        egui::ComboBox::from_label("Camera route")
            .selected_text(match self.route {
                Route::Surface => "Surface centreline",
                Route::Keyframes => "Captured keyframes",
            })
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut self.route, Route::Surface, "Surface centreline");
                ui.selectable_value(&mut self.route, Route::Keyframes, "Captured keyframes");
            });
        if self.route != previous {
            self.stop();
            self.progress = 0.0;
        }
        if self.route == Route::Surface {
            ui.add(egui::Slider::new(&mut self.look_ahead, 0.0..=5.0).text("look ahead % of path"));
            ui.add(egui::Slider::new(&mut self.roll, -180.0..=180.0).text("roll offset °"));
            ui.checkbox(&mut self.reverse, "Reverse direction");
            if surface.and_then(|s| s.camera_frame(0.0)).is_none() {
                ui.label("This surface has no centreline. Use captured keyframes.");
            }
        } else {
            if ui.button("Add current camera pose").clicked() {
                self.keyframes.push(CameraPose::capture(camera));
            }
            ui.small("Fly to each view, release the mouse, then capture it. Positions are editable below.");
            let mut remove = None;
            for (i, pose) in self.keyframes.iter_mut().enumerate() {
                ui.push_id(i, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(format!("{}", i + 1));
                        if ui.small_button("Use current view").clicked() {
                            *pose = CameraPose::capture(camera);
                        }
                        if ui.small_button("Remove").clicked() {
                            remove = Some(i);
                        }
                    });
                    ui.horizontal(|ui| {
                        for (label, value) in [
                            ("X", &mut pose.position.x),
                            ("Y", &mut pose.position.y),
                            ("Z", &mut pose.position.z),
                        ] {
                            ui.add(
                                egui::DragValue::new(value)
                                    .prefix(label)
                                    .speed(0.05)
                                    .range(-500.0..=500.0),
                            );
                        }
                    });
                });
            }
            if let Some(i) = remove {
                self.keyframes.remove(i);
            }
            if self.keyframes.len() < 2 {
                ui.label("Capture at least two poses.");
            }
        }
        ui.add(
            egui::Slider::new(&mut self.duration, 2.0..=300.0)
                .logarithmic(true)
                .text("seconds / route"),
        );
        ui.checkbox(&mut self.looping, "Loop route");
        let available = self.sample(surface).is_some();
        ui.add_enabled_ui(available, |ui| {
            if ui
                .add(egui::Slider::new(&mut self.progress, 0.0..=1.0).text("route position"))
                .changed()
            {
                self.engaged = true;
                self.playing = false;
            }
            ui.horizontal(|ui| {
                if ui
                    .button(if self.playing {
                        "Pause camera"
                    } else {
                        "Play camera"
                    })
                    .clicked()
                {
                    if self.playing {
                        self.playing = false;
                    } else {
                        self.play();
                    }
                }
                if ui.button("Start of route").clicked() {
                    self.progress = 0.0;
                    self.engaged = true;
                    self.playing = false;
                }
                if ui.button("Free flight").clicked() {
                    self.stop();
                    camera.free_flight();
                }
            });
        });
        ui.small("Camera playback is independent of simulation playback. Clicking the scene takes manual control.");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::surface::SurfaceKind;

    #[test]
    fn surface_camera_follows_sweep_and_closes_with_no_roll_flip() {
        for kind in SurfaceKind::ALL {
            let surface = Surface::new(kind);
            let mut route = CameraPath {
                look_ahead: 0.0,
                ..Default::default()
            };
            if kind == SurfaceKind::Plane {
                assert!(route.sample(Some(&surface)).is_none());
                continue;
            }
            let mut camera = Camera::default();
            for i in 0..=100 {
                route.progress = i as f32 / 100.0;
                let pose = route.sample(Some(&surface)).unwrap();
                let frame = surface.camera_frame(route.progress).unwrap();
                assert!(pose.position.distance(frame.center) < 1e-5);
                assert!((pose.orientation * -Vec3::Z).dot(frame.tangent) > 0.999);
                assert!((pose.orientation * Vec3::Y).dot(frame.normal) > 0.999);
                camera.set_pose(pose.position, pose.orientation);
                assert!(camera.view_projection(1.5).is_finite());
                assert!(camera.view_depth(pose.position + frame.tangent) > 0.99);
            }
            route.progress = 0.0;
            let start = route.sample(Some(&surface)).unwrap();
            route.progress = 1.0;
            let end = route.sample(Some(&surface)).unwrap();
            assert!(start.position.distance(end.position) < 1e-4);
            assert!(start.orientation.dot(end.orientation).abs() > 0.9999);
        }
    }

    #[test]
    fn playback_pause_loop_end_and_unsupported_surface() {
        let surface = Surface::new(SurfaceKind::Trefoil);
        let mut route = CameraPath {
            engaged: true,
            playing: true,
            duration: 10.0,
            looping: false,
            ..Default::default()
        };
        let mut camera = Camera::default();
        route.update(5.0, Some(&surface), &mut camera);
        assert_eq!(route.progress, 0.5);
        route.playing = false;
        let pose = camera.position;
        route.update(5.0, Some(&surface), &mut camera);
        assert_eq!(camera.position, pose);
        route.playing = true;
        route.update(10.0, Some(&surface), &mut camera);
        assert_eq!(route.progress, 1.0);
        assert!(!route.playing);
        route.looping = true;
        route.playing = true;
        route.update(2.5, Some(&surface), &mut camera);
        assert_eq!(route.progress, 0.25);
        route.update(0.1, Some(&Surface::new(SurfaceKind::Plane)), &mut camera);
        assert!(!route.playing && !route.engaged);
    }

    #[test]
    fn captured_poses_interpolate_position_and_roll_and_loop() {
        let surface = Surface::default();
        let a = CameraPose {
            position: Vec3::ZERO,
            orientation: Quat::IDENTITY,
        };
        let b = CameraPose {
            position: Vec3::X * 10.0,
            orientation: Quat::from_rotation_z(1.0),
        };
        let mut route = CameraPath {
            route: Route::Keyframes,
            keyframes: vec![a, b],
            looping: false,
            progress: 0.5,
            ..Default::default()
        };
        let middle = route.sample(Some(&surface)).unwrap();
        assert_eq!(middle.position, Vec3::X * 5.0);
        assert!(middle.orientation.dot(Quat::from_rotation_z(0.5)).abs() > 0.9999);
        route.progress = 1.0;
        assert_eq!(route.sample(Some(&surface)).unwrap().position, b.position);
        route.looping = true;
        assert_eq!(route.sample(Some(&surface)).unwrap().position, a.position);
    }

    #[test]
    fn lookahead_reverse_and_collinear_up_produce_valid_orientation() {
        let surface = Surface::new(SurfaceKind::Trefoil);
        let route = CameraPath {
            reverse: true,
            progress: 0.3,
            ..Default::default()
        };
        let pose = route.sample(Some(&surface)).unwrap();
        let target = surface
            .camera_frame(0.7 - route.look_ahead / 100.0)
            .unwrap();
        assert!(
            (pose.orientation * -Vec3::Z).dot((target.center - pose.position).normalize()) > 0.999
        );
        let pose = CameraPose::looking(Vec3::ZERO, Vec3::Y, Vec3::Y);
        assert!(pose.orientation.is_finite());
    }
}
