use bytemuck::{Pod, Zeroable};
use glam::Vec3;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct Vertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub color: [f32; 4],
    pub uv: [f32; 2],
    pub texture_strength: f32,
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

/// Cell footprints come from the simulation's board, not the surface equation.
pub fn mesh(
    surface: &dyn ParametricSurface,
    board: &crate::board::Board,
    appearance: &dyn crate::appearance::CellAppearance,
) -> Vec<Vertex> {
    use crate::board::CellGeometry;
    let vertices_per_cell = match board.geometry() {
        CellGeometry::Square => 12,
        CellGeometry::Hex => 18,
    };
    let mut vertices = Vec::with_capacity(board.len() * vertices_per_cell);
    for i in 0..board.len() {
        let visual = appearance.cell(i);
        let corners = board.corners(i, appearance.gap());
        let min = corners.iter().copied().reduce(glam::Vec2::min).unwrap();
        let max = corners.iter().copied().reduce(glam::Vec2::max).unwrap();
        let vertex = |uv: glam::Vec2| {
            let (p, n) = surface.sample(uv.x, uv.y);
            Vertex {
                position: p.to_array(),
                normal: n.to_array(),
                color: visual.color,
                uv: ((uv - min) / (max - min)).to_array(),
                texture_strength: visual.texture_strength,
            }
        };
        let center = vertex(board.center(i));
        // A center fan bends each polygon onto the surface (six faces per hex).
        // Reverse UV winding because both current surfaces have du × dv inward.
        for j in 0..corners.len() {
            vertices.extend([
                center,
                vertex(corners[(j + 1) % corners.len()]),
                vertex(corners[j]),
            ]);
        }
    }
    vertices
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gap_percentage_scales_every_polygon_and_zero_has_shared_edges() {
        use crate::{
            appearance::{BinaryAppearance, CellAppearance, CellColors},
            board::{
                Board,
                hex::{HexBoard, HexOrientation},
            },
        };
        let boards = [
            Board::square(6, 6),
            HexBoard::new(6, 6, HexOrientation::Pointy).into(),
            HexBoard::new(6, 6, HexOrientation::Flat).into(),
        ];
        for board in boards {
            let mut appearance = BinaryAppearance::new(
                6,
                &vec![false; board.len()],
                CellColors {
                    active: [1.0; 3],
                    inactive: [[0.0; 3]; 2],
                },
            );
            appearance.gap_percent = 0.0;
            let corners = board.corners(7, appearance.gap());
            let neighbour_corners = board.corners(8, appearance.gap());
            assert_eq!(
                corners
                    .iter()
                    .filter(|&&a| neighbour_corners.iter().any(|&b| a.distance(b) < 1e-5))
                    .count(),
                2
            );
            appearance.gap_percent = 50.0;
            let inset = board.corners(7, appearance.gap());
            for (a, b) in corners.iter().zip(inset) {
                assert!(
                    (b.distance(board.center(7)) / a.distance(board.center(7)) - 0.5).abs() < 1e-5
                );
            }
        }
    }

    #[test]
    fn both_simulators_produce_outward_finite_meshes_on_both_surfaces() {
        use crate::{
            board::{CellGeometry, hex::HexOrientation},
            simulations::SimulationKind,
        };
        for kind in SimulationKind::ALL {
            let mut simulation = kind.create();
            for orientation in [HexOrientation::Pointy, HexOrientation::Flat] {
                simulation.set_hex_orientation(orientation);
                let vertices_per_cell = match simulation.board().geometry() {
                    CellGeometry::Square => 12,
                    CellGeometry::Hex => 18,
                };
                for kind in [SurfaceKind::Plane, SurfaceKind::Torus] {
                    let surface = Surface {
                        kind,
                        ..Default::default()
                    };
                    let vertices = mesh(&surface, simulation.board(), simulation.appearance());
                    assert_eq!(vertices.len(), simulation.board().len() * vertices_per_cell);
                    for triangle in vertices.as_chunks::<3>().0 {
                        let a = Vec3::from_array(triangle[0].position);
                        let b = Vec3::from_array(triangle[1].position);
                        let c = Vec3::from_array(triangle[2].position);
                        let normal = Vec3::from_array(triangle[0].normal);
                        assert!(a.is_finite() && b.is_finite() && c.is_finite());
                        assert!((b - a).cross(c - a).dot(normal) > 0.0);
                    }
                }
            }
        }
    }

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
