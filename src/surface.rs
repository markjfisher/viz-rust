use bytemuck::{Pod, Zeroable};
use glam::Vec3;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct Vertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub color: [f32; 3],
}

/// Maps normalized grid coordinates to a position and outward normal.
pub trait ParametricSurface {
    fn sample(&self, u: f32, v: f32) -> (Vec3, Vec3);
}

#[derive(Clone, Copy, PartialEq, Default)]
pub enum SurfaceKind {
    #[default]
    Torus,
    Plane,
}

pub struct Surface {
    pub kind: SurfaceKind,
    pub major_radius: f32,
    pub minor_radius: f32,
}

impl Default for Surface {
    fn default() -> Self {
        Self {
            kind: SurfaceKind::Torus,
            major_radius: 3.8,
            minor_radius: 1.4,
        }
    }
}

impl ParametricSurface for Surface {
    fn sample(&self, u: f32, v: f32) -> (Vec3, Vec3) {
        match self.kind {
            SurfaceKind::Plane => (Vec3::new((u - 0.5) * 12.0, 0.0, (v - 0.5) * 8.0), Vec3::Y),
            SurfaceKind::Torus => {
                let (su, cu) = (u * std::f32::consts::TAU).sin_cos();
                let (sv, cv) = (v * std::f32::consts::TAU).sin_cos();
                let r = self.major_radius + self.minor_radius * cv;
                (
                    Vec3::new(r * cu, self.minor_radius * sv, r * su),
                    Vec3::new(cv * cu, sv, cv * su),
                )
            }
        }
    }
}

pub fn mesh(
    surface: &dyn ParametricSurface,
    width: usize,
    height: usize,
    cells: &[bool],
) -> Vec<Vertex> {
    assert_eq!(cells.len(), width * height);
    let mut vertices = Vec::with_capacity(width * height * 6);
    for y in 0..height {
        for x in 0..width {
            let color = if cells[y * width + x] {
                [0.12, 0.85, 0.64]
            } else if (x + y) % 2 == 0 {
                [0.065, 0.12, 0.20]
            } else {
                [0.09, 0.17, 0.26]
            };
            let corners = [(0.06, 0.06), (0.94, 0.06), (0.94, 0.94), (0.06, 0.94)];
            let quad = corners.map(|(dx, dy)| {
                let (p, n) = surface.sample(
                    (x as f32 + dx) / width as f32,
                    (y as f32 + dy) / height as f32,
                );
                Vertex {
                    position: p.to_array(),
                    normal: n.to_array(),
                    color,
                }
            });
            for i in [0, 2, 1, 0, 3, 2] {
                vertices.push(quad[i]);
            }
        }
    }
    vertices
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn torus_is_periodic_with_unit_normals() {
        let surface = Surface::default();
        for t in [0.0, 0.2, 0.7, 1.0] {
            assert!(surface.sample(0.0, t).0.distance(surface.sample(1.0, t).0) < 1e-5);
            assert!(surface.sample(t, 0.0).0.distance(surface.sample(t, 1.0).0) < 1e-5);
            assert!((surface.sample(t, t).1.length() - 1.0).abs() < 1e-5);
        }
    }
}
