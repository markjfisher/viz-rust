//! Lorenz's continuous dynamical system, integrated in f64 with fixed-step RK4.
use crate::{simulation::Simulation, surface::Vertex};
use glam::{DVec3, Quat, Vec3};
use std::collections::VecDeque;

const DT: f64 = 0.005;
const SCALE: f32 = 0.22;
const SIDES: usize = 6;

#[derive(Clone, Copy)]
struct Parameters {
    sigma: f64,
    rho: f64,
    beta: f64,
}
impl Default for Parameters {
    fn default() -> Self {
        Self {
            sigma: 10.0,
            rho: 28.0,
            beta: 8.0 / 3.0,
        }
    }
}
impl Parameters {
    fn derivative(self, p: DVec3) -> DVec3 {
        DVec3::new(
            self.sigma * (p.y - p.x),
            p.x * (self.rho - p.z) - p.y,
            p.x * p.y - self.beta * p.z,
        )
    }
    fn integrate(self, p: DVec3, dt: f64) -> DVec3 {
        let a = self.derivative(p);
        let b = self.derivative(p + a * (dt * 0.5));
        let c = self.derivative(p + b * (dt * 0.5));
        let d = self.derivative(p + c * dt);
        p + (a + 2.0 * b + 2.0 * c + d) * (dt / 6.0)
    }
}

pub struct Lorenz {
    parameters: Parameters,
    states: [DVec3; 2],
    trails: [VecDeque<Vec3>; 2],
    trail_length: usize,
    thickness: f32,
    separation: f64,
    accumulator: f64,
    ticks: u64,
    error: bool,
}
impl Default for Lorenz {
    fn default() -> Self {
        let mut scene = Self {
            parameters: Default::default(),
            states: [DVec3::ZERO; 2],
            trails: Default::default(),
            trail_length: 3000,
            thickness: 0.018,
            separation: 0.001,
            accumulator: 0.0,
            ticks: 0,
            error: false,
        };
        scene.reset();
        scene
    }
}
impl Lorenz {
    fn world(p: DVec3) -> Vec3 {
        // Put the Lorenz Z axis upright and centre the classic butterfly.
        Vec3::new(p.x as f32, p.z as f32 - 25.0, p.y as f32) * SCALE
    }
    fn integrate_tick(&mut self) {
        if self.error {
            return;
        }
        let next = self.states.map(|p| self.parameters.integrate(p, DT));
        if next.iter().any(|p| !p.is_finite() || p.length() > 10000.0) {
            self.error = true;
            return;
        }
        self.states = next;
        for (trail, state) in self.trails.iter_mut().zip(self.states) {
            trail.push_back(Self::world(state));
            while trail.len() > self.trail_length {
                trail.pop_front();
            }
        }
        self.ticks += 1;
    }
}
impl Simulation for Lorenz {
    fn name(&self) -> &str {
        "Lorenz attractor"
    }
    fn description(&self) -> &str {
        "Two nearby initial states · continuous 3D chaos"
    }
    fn generation(&self) -> u64 {
        self.ticks
    }
    fn reset(&mut self) {
        self.states = [DVec3::ONE, DVec3::new(1.0 + self.separation, 1.0, 1.0)];
        self.trails = Default::default();
        self.ticks = 0;
        self.accumulator = 0.0;
        self.error = false;
        // Start with a visible history, rather than making users wait for a shape.
        for _ in 0..4000 {
            self.integrate_tick();
        }
    }
    fn step(&mut self) {
        for _ in 0..10 {
            self.integrate_tick();
        }
    }
    fn advance_continuous(&mut self, dt: f32, running: bool, rate: f32) -> Option<bool> {
        if !running || rate <= 0.0 || self.error {
            self.accumulator = 0.0;
            return Some(false);
        }
        self.accumulator += dt.max(0.0) as f64 * rate as f64 / 6.0;
        let before = self.ticks;
        while self.accumulator + 1e-12 >= DT {
            self.integrate_tick();
            self.accumulator -= DT;
            if self.error {
                break;
            }
        }
        Some(self.ticks != before)
    }
    fn scene_radius(&self) -> f32 {
        self.trails
            .iter()
            .flatten()
            .map(|p| p.length())
            .fold(1.0, f32::max)
            + 0.3
    }
    fn scene_controls(&mut self, ui: &mut egui::Ui) -> bool {
        ui.label(format!(
            "Model time {:.2} · separation {:.5}",
            self.ticks as f64 * DT,
            self.states[0].distance(self.states[1])
        ));
        ui.small("Cyan and orange start only a tiny distance apart. Watch their paths diverge.");
        ui.small("Speed 6 = 1 model second / real second. Step advances 0.05 model seconds.");
        ui.small(
            "Reset includes 20 model seconds of history so the attractor is immediately visible.",
        );
        ui.monospace("dx/dt = σ(y − x)\ndy/dt = x(ρ − z) − y\ndz/dt = xy − βz");
        let mut reset = false;
        ui.horizontal(|ui| {
            if ui.button("Classic chaos").clicked() {
                self.parameters = Default::default();
                reset = true;
            }
            if ui.button("Converge to origin").clicked() {
                self.parameters.rho = 0.5;
                reset = true;
            }
        });
        reset |= ui
            .add(egui::Slider::new(&mut self.parameters.sigma, 1.0..=30.0).text("σ"))
            .changed();
        reset |= ui
            .add(egui::Slider::new(&mut self.parameters.rho, 0.0..=60.0).text("ρ"))
            .changed();
        reset |= ui
            .add(egui::Slider::new(&mut self.parameters.beta, 0.5..=8.0).text("β"))
            .changed();
        reset |= ui
            .add(
                egui::Slider::new(&mut self.separation, 0.000001..=0.1)
                    .logarithmic(true)
                    .text("initial separation"),
            )
            .changed();
        let mut changed = ui
            .add(egui::Slider::new(&mut self.trail_length, 200..=8000).text("trail samples"))
            .changed();
        changed |= ui
            .add(egui::Slider::new(&mut self.thickness, 0.004..=0.08).text("trail radius"))
            .changed();
        for trail in &mut self.trails {
            while trail.len() > self.trail_length {
                trail.pop_front();
            }
        }
        if reset {
            self.reset();
        }
        if self.error {
            ui.colored_label(
                egui::Color32::YELLOW,
                "Integration stopped: non-finite or unbounded state. Reset or change parameters.",
            );
        }
        changed || reset
    }
    fn scene_mesh(&self) -> Vec<Vertex> {
        let mut vertices = Vec::new();
        for (trail, base) in self
            .trails
            .iter()
            .zip([[0.03, 0.9, 1.0], [1.0, 0.32, 0.04]])
        {
            let points: Vec<_> = trail.iter().copied().collect();
            let mut previous: Option<[Vertex; SIDES]> = None;
            let mut previous_tangent = Vec3::Z;
            let mut normal = Vec3::X;
            for (i, &point) in points.iter().enumerate() {
                let tangent = (points[(i + 1).min(points.len() - 1)] - points[i.saturating_sub(1)])
                    .normalize_or_zero();
                if tangent.length_squared() < 0.5 {
                    continue;
                }
                normal = Quat::from_rotation_arc(previous_tangent, tangent) * normal;
                normal = (normal - tangent * tangent.dot(normal)).normalize_or_zero();
                if normal.length_squared() < 0.5 {
                    normal = tangent.any_orthonormal_vector();
                }
                previous_tangent = tangent;
                let age = i as f32 / (points.len() - 1).max(1) as f32;
                let brightness = 0.2 + 0.8 * age;
                let ring = std::array::from_fn(|side| {
                    let (s, c) = (side as f32 * std::f32::consts::TAU / SIDES as f32).sin_cos();
                    let n = normal * c + tangent.cross(normal) * s;
                    Vertex {
                        position: (point + n * self.thickness).to_array(),
                        normal: n.to_array(),
                        color: [
                            base[0] * brightness,
                            base[1] * brightness,
                            base[2] * brightness,
                            1.0,
                        ],
                        uv: [0.0; 2],
                        texture_strength: 0.0,
                    }
                });
                if let Some(old) = previous {
                    for j in 0..SIDES {
                        let k = (j + 1) % SIDES;
                        vertices.extend([old[j], old[k], ring[j], ring[j], old[k], ring[k]]);
                    }
                }
                previous = Some(ring);
            }
            if let Some(&head) = points.last() {
                // Bright octahedral marker makes the moving tip easy to follow.
                let r = self.thickness.max(0.025) * 3.0;
                for x in [-1.0, 1.0] {
                    for y in [-1.0, 1.0] {
                        for z in [-1.0, 1.0] {
                            let n = Vec3::new(x, y, z).normalize();
                            for offset in [Vec3::X * x, Vec3::Y * y, Vec3::Z * z] {
                                vertices.push(Vertex {
                                    position: (head + offset * r).to_array(),
                                    normal: n.to_array(),
                                    color: [base[0], base[1], base[2], 1.0],
                                    uv: [0.0; 2],
                                    texture_strength: 0.0,
                                });
                            }
                        }
                    }
                }
            }
        }
        vertices
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn equilibria_are_stationary_and_rk4_converges() {
        let p = Parameters::default();
        assert_eq!(p.derivative(DVec3::ZERO), DVec3::ZERO);
        let x = (p.beta * (p.rho - 1.0)).sqrt();
        assert!(p.derivative(DVec3::new(x, x, p.rho - 1.0)).length() < 1e-12);
        let integrate = |dt: f64, count| {
            let mut state = DVec3::ONE;
            for _ in 0..count {
                state = p.integrate(state, dt);
            }
            state
        };
        let reference = integrate(0.000625, 1600);
        let coarse = integrate(0.01, 100).distance(reference);
        let fine = integrate(0.005, 200).distance(reference);
        assert!(fine < coarse / 8.0);
    }
    #[test]
    fn continuous_clock_is_independent_of_display_rate_and_pause() {
        let mut a = Lorenz::default();
        let mut b = Lorenz::default();
        for _ in 0..64 {
            a.advance_continuous(1.0 / 64.0, true, 6.0);
        }
        for _ in 0..16 {
            b.advance_continuous(1.0 / 16.0, true, 6.0);
        }
        assert_eq!(a.ticks, 4200);
        assert_eq!(a.states, b.states);
        let before = a.states;
        assert_eq!(a.advance_continuous(5.0, false, 6.0), Some(false));
        assert_eq!(a.advance_continuous(5.0, true, 0.0), Some(false));
        assert_eq!(before, a.states);
        a.step();
        assert_eq!(a.ticks, 4210);
        a.reset();
        assert_eq!(a.states, Lorenz::default().states);
    }
    #[test]
    fn trails_are_bounded_and_geometry_is_finite_without_a_board() {
        let mut scene = Lorenz::default();
        for _ in 0..10000 {
            scene.integrate_tick();
        }
        assert!(!scene.error);
        assert!(scene.board().is_none() && scene.appearance().is_none());
        assert!(
            scene
                .trails
                .iter()
                .all(|trail| trail.len() == scene.trail_length)
        );
        assert!(scene.states[0].distance(scene.states[1]) > 0.01);
        let mesh = scene.scene_mesh();
        assert!(!mesh.is_empty() && mesh.len().is_multiple_of(3));
        assert!(mesh.iter().all(|v| Vec3::from_array(v.position).is_finite()
            && (Vec3::from_array(v.normal).length() - 1.0).abs() < 1e-4));
    }
}
