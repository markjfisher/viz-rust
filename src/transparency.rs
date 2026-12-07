use crate::{camera::Camera, surface::Vertex};
use glam::Vec3;

/// Opaque triangles write depth first. Translucent triangles are drawn in
/// back-to-front view-depth order without depth writes. Fully invisible cells
/// contribute neither colour nor depth. Centroid sorting is suitable for these
/// small non-intersecting tiles; it is not general order-independent transparency.
pub fn ordered_vertices(vertices: &[Vertex], camera: &Camera) -> (Vec<Vertex>, u32) {
    let mut result = Vec::with_capacity(vertices.len());
    let mut translucent = Vec::new();
    for triangle in vertices.as_chunks::<3>().0 {
        // All three vertices of a cell carry the same material/opacity.
        let alpha = triangle[0].color[3];
        if alpha <= 0.0 {
            continue;
        }
        if alpha >= 1.0 {
            result.extend_from_slice(triangle);
        } else {
            let center = triangle
                .iter()
                .map(|v| Vec3::from_array(v.position))
                .sum::<Vec3>()
                / 3.0;
            translucent.push((camera.view_depth(center), triangle));
        }
    }
    let opaque_count = result.len() as u32;
    translucent.sort_by(|a, b| b.0.total_cmp(&a.0));
    for (_, triangle) in translucent {
        result.extend_from_slice(triangle);
    }
    (result, opaque_count)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn triangle(z: f32, alpha: f32) -> [Vertex; 3] {
        [Vertex {
            position: [0.0, 0.0, z],
            normal: [0.0, 1.0, 0.0],
            color: [1.0, 1.0, 1.0, alpha],
            uv: [0.0; 2],
            texture_strength: 0.0,
        }; 3]
    }
    #[test]
    fn opacity_passes_and_camera_dependent_sort_order() {
        let mut vertices = Vec::new();
        for (z, a) in [(5.0, 0.5), (0.0, 0.0), (3.0, 1.0), (-5.0, 0.5)] {
            vertices.extend(triangle(z, a));
        }
        let mut camera = Camera::default();
        let (sorted, opaque) = ordered_vertices(&vertices, &camera);
        assert_eq!(opaque, 3);
        assert_eq!(sorted.len(), 9);
        assert_eq!(sorted[3].position[2], -5.0);
        assert_eq!(sorted[6].position[2], 5.0);
        camera.look(std::f64::consts::PI / camera.sensitivity as f64, 0.0);
        let (sorted, _) = ordered_vertices(&vertices, &camera);
        assert_eq!(sorted[3].position[2], 5.0);
    }
}
