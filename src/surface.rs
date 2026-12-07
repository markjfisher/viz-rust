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
    fn subdivisions(&self) -> u32 {
        1
    }
    fn sample(&self, u: f32, v: f32) -> (Vec3, Vec3);
}

mod shapes;
pub use shapes::{Surface, SurfaceKind, SurfaceSettings};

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
    let detail = surface.subdivisions() as usize;
    let mut vertices = Vec::with_capacity(board.len() * vertices_per_cell * detail * detail);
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
        let center = board.center(i);
        // Subdivide in parameter space, before evaluating the equation. This
        // bends a cell along a complex path without changing its simulation ID.
        for j in 0..corners.len() {
            let a = center;
            let b = corners[(j + 1) % corners.len()];
            let c = corners[j];
            let point = |row: usize, col: usize| {
                a + (b - a) * (row as f32 / detail as f32) + (c - a) * (col as f32 / detail as f32)
            };
            let mut triangle = |points: [glam::Vec2; 3]| {
                let mut tri = points.map(vertex);
                let [p0, p1, p2] = tri.map(|v| Vec3::from_array(v.position));
                let normal = tri.iter().map(|v| Vec3::from_array(v.normal)).sum::<Vec3>();
                // Keep winding consistent with the surface's outward normals,
                // including equations whose UV orientation differs.
                if (p1 - p0).cross(p2 - p0).dot(normal) < 0.0 {
                    tri.swap(1, 2);
                }
                vertices.extend(tri);
            };
            for row in 0..detail {
                for col in 0..detail - row {
                    triangle([point(row, col), point(row + 1, col), point(row, col + 1)]);
                    if row + col + 1 < detail {
                        triangle([
                            point(row + 1, col),
                            point(row + 1, col + 1),
                            point(row, col + 1),
                        ]);
                    }
                }
            }
        }
    }
    vertices
}

/// Geometry is rebuilt only when the board, gap or surface changes. Animation
/// updates material attributes in-place instead of re-evaluating path equations.
#[derive(Default)]
pub struct MeshCache {
    key: Option<GeometryKey>,
    vertices: Vec<Vertex>,
}

#[derive(PartialEq)]
struct GeometryKey {
    revision: u64,
    settings: SurfaceSettings,
    dimensions: (usize, usize),
    geometry: crate::board::CellGeometry,
    orientation: Option<crate::board::hex::HexOrientation>,
    gap: u32,
}

impl MeshCache {
    pub fn update(
        &mut self,
        surface: &Surface,
        board: &crate::board::Board,
        appearance: &dyn crate::appearance::CellAppearance,
    ) -> &mut [Vertex] {
        let key = GeometryKey {
            revision: surface.revision(),
            settings: surface.settings(),
            dimensions: board.dimensions(),
            geometry: board.geometry(),
            orientation: board.as_hex().map(|h| h.orientation()),
            gap: appearance.gap().to_bits(),
        };
        if self.key.as_ref() != Some(&key) {
            self.vertices = mesh(surface, board, appearance);
            self.key = Some(key);
        } else {
            let per_cell = self.vertices.len() / board.len();
            for (i, vertices) in self.vertices.chunks_exact_mut(per_cell).enumerate() {
                let visual = appearance.cell(i);
                for vertex in vertices {
                    vertex.color = visual.color;
                    vertex.texture_strength = visual.texture_strength;
                }
            }
        }
        &mut self.vertices
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cache_updates_materials_and_invalidates_for_gap_and_replacement_surface() {
        use crate::{
            appearance::{BinaryAppearance, CellColors},
            board::Board,
        };
        let board = Board::square(6, 6);
        let mut appearance = BinaryAppearance::new(
            6,
            &vec![true; board.len()],
            CellColors {
                active: [1.0; 3],
                inactive: [[0.0; 3]; 2],
            },
        );
        let mut cache = MeshCache::default();
        let surface = Surface::default();
        let initial = cache.update(&surface, &board, &appearance).to_vec();
        appearance.opacity_percent = 25.0;
        let updated = cache.update(&surface, &board, &appearance);
        for (before, after) in initial.iter().zip(updated.iter()) {
            assert_eq!(before.position, after.position);
            assert_eq!(before.normal, after.normal);
            assert_eq!(after.color[3], 0.25);
        }
        appearance.gap_percent = 40.0;
        let inset = cache.update(&surface, &board, &appearance);
        assert!(
            initial
                .iter()
                .zip(inset.iter())
                .any(|(a, b)| a.position != b.position)
        );
        let plane = Surface::new(SurfaceKind::Plane);
        let replaced = cache.update(&plane, &board, &appearance);
        let expected = mesh(&plane, &board, &appearance);
        assert_eq!(
            bytemuck::cast_slice::<Vertex, u8>(replaced),
            bytemuck::cast_slice::<Vertex, u8>(&expected)
        );
    }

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
    fn both_simulators_produce_outward_finite_meshes_on_all_surfaces() {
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
                for kind in SurfaceKind::ALL {
                    let surface = Surface::new(kind);
                    let settings = surface.settings();
                    simulation.resize(settings.columns, settings.rows);
                    let vertices = mesh(&surface, simulation.board(), simulation.appearance());
                    assert_eq!(
                        vertices.len(),
                        simulation.board().len()
                            * vertices_per_cell
                            * surface.subdivisions().pow(2) as usize
                    );
                    for triangle in vertices.as_chunks::<3>().0 {
                        let a = Vec3::from_array(triangle[0].position);
                        let b = Vec3::from_array(triangle[1].position);
                        let c = Vec3::from_array(triangle[2].position);
                        let normal = triangle
                            .iter()
                            .map(|v| Vec3::from_array(v.normal))
                            .sum::<Vec3>()
                            .normalize();
                        assert!(a.is_finite() && b.is_finite() && c.is_finite());
                        let geometric = (b - a).cross(c - a);
                        assert!(geometric.is_finite() && geometric.length_squared() > 1e-16);
                        assert!(
                            geometric.dot(normal) > -1e-5,
                            "{kind:?} {orientation:?}: dot={} positions={a:?},{b:?},{c:?}",
                            geometric.dot(normal)
                        );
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
