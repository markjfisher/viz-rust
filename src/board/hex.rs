use glam::Vec2;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum HexOrientation {
    #[default]
    Pointy,
    Flat,
}

/// Reusable wrapping hex topology and UV layout. No simulation rules or state.
/// Pointy uses odd-row offsets; flat uses odd-column offsets. Axial coordinates
/// and their six directions are independent of the chosen visual orientation.
#[derive(Clone, Debug)]
pub struct HexBoard {
    width: usize,
    height: usize,
    orientation: HexOrientation,
}

impl HexBoard {
    pub fn new(width: usize, height: usize, orientation: HexOrientation) -> Self {
        assert!(
            width >= 3 && height >= 3,
            "Boards need at least 3 cells per axis"
        );
        match orientation {
            HexOrientation::Pointy => assert!(
                height.is_multiple_of(2),
                "Wrapping pointy hex boards require an even row count"
            ),
            HexOrientation::Flat => assert!(
                width.is_multiple_of(2),
                "Wrapping flat hex boards require an even column count"
            ),
        }
        Self {
            width,
            height,
            orientation,
        }
    }

    pub fn orientation(&self) -> HexOrientation {
        self.orientation
    }
    pub fn supports_orientation(&self, orientation: HexOrientation) -> bool {
        match orientation {
            HexOrientation::Pointy => self.height.is_multiple_of(2),
            HexOrientation::Flat => self.width.is_multiple_of(2),
        }
    }
    pub fn dimensions(&self) -> (usize, usize) {
        (self.width, self.height)
    }
    pub fn len(&self) -> usize {
        self.width * self.height
    }

    /// Axial -> row-major index. Convert to offsets BEFORE wrapping, so seams
    /// follow the rectangular domain rather than shearing in axial space.
    pub fn index(&self, q: isize, r: isize) -> usize {
        let (col, row) = match self.orientation {
            HexOrientation::Pointy => (q + r.div_euclid(2), r),
            HexOrientation::Flat => (q, r + q.div_euclid(2)),
        };
        row.rem_euclid(self.height as isize) as usize * self.width
            + col.rem_euclid(self.width as isize) as usize
    }

    pub fn axial(&self, index: usize) -> (isize, isize) {
        assert!(index < self.len());
        let col = (index % self.width) as isize;
        let row = (index / self.width) as isize;
        match self.orientation {
            HexOrientation::Pointy => (col - row.div_euclid(2), row),
            HexOrientation::Flat => (col, row - col.div_euclid(2)),
        }
    }

    pub fn neighbours(&self, index: usize) -> [usize; 6] {
        let (q, r) = self.axial(index);
        [(1, 0), (0, 1), (-1, 1), (-1, 0), (0, -1), (1, -1)]
            .map(|(dq, dr)| self.index(q + dq, r + dr))
    }

    pub fn center(&self, index: usize) -> Vec2 {
        assert!(index < self.len());
        let col = index % self.width;
        let row = index / self.width;
        let offset = match self.orientation {
            HexOrientation::Pointy => Vec2::new((row % 2) as f32 * 0.5, 0.0),
            HexOrientation::Flat => Vec2::new(0.0, (col % 2) as f32 * 0.5),
        };
        (Vec2::new(col as f32 + 0.5, row as f32 + 0.5) + offset)
            / Vec2::new(self.width as f32, self.height as f32)
    }

    /// Counterclockwise UV perimeter. Leave seam-crossing coordinates unwrapped
    /// so a periodic surface can sample them without giant seam triangles.
    pub fn corners(&self, index: usize, inset: f32) -> [Vec2; 6] {
        let center = self.center(index);
        let scale = Vec2::new(self.width as f32, self.height as f32);
        std::array::from_fn(|i| {
            let angle = i as f32 * std::f32::consts::PI / 3.0;
            let offset = match self.orientation {
                HexOrientation::Pointy => {
                    let angle = angle + std::f32::consts::PI / 6.0;
                    Vec2::new(angle.cos() / 3_f32.sqrt(), angle.sin() * 2.0 / 3.0)
                }
                HexOrientation::Flat => {
                    Vec2::new(angle.cos() * 2.0 / 3.0, angle.sin() / 3_f32.sqrt())
                }
            };
            center + offset * (1.0 - inset) / scale
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn both_orientations_have_reciprocal_neighbours_and_shared_seam_edges() {
        for board in [
            HexBoard::new(5, 6, HexOrientation::Pointy),
            HexBoard::new(6, 5, HexOrientation::Flat),
        ] {
            for i in 0..board.len() {
                let (q, r) = board.axial(i);
                assert_eq!(board.index(q, r), i);
                let neighbours = board.neighbours(i);
                assert_eq!(neighbours.into_iter().collect::<HashSet<_>>().len(), 6);
                assert!(!neighbours.contains(&i));
                for j in neighbours {
                    assert!(board.neighbours(j).contains(&i));
                    let a = board.corners(i, 0.0);
                    let b = board.corners(j, 0.0);
                    let shared = a
                        .iter()
                        .filter(|p| {
                            b.iter().any(|q| {
                                let delta = **p - *q;
                                (delta - delta.round()).length() < 1e-5
                            })
                        })
                        .count();
                    assert_eq!(shared, 2, "{:?}: {i} and {j}", board.orientation());
                }
            }
            let (w, h) = board.dimensions();
            assert!(board.neighbours(0).iter().any(|&j| j % w == w - 1));
            assert!(board.neighbours(0).iter().any(|&j| j / w == h - 1));
        }
    }

    #[test]
    fn pointy_has_vertical_tips_and_flat_has_horizontal_tips() {
        for orientation in [HexOrientation::Pointy, HexOrientation::Flat] {
            let board = HexBoard::new(8, 8, orientation);
            let center = board.center(0);
            let corners = board.corners(0, 0.0);
            let offsets = corners.map(|p| p - center);
            let vertical_tips = offsets.iter().filter(|p| p.x.abs() < 1e-6).count();
            let horizontal_tips = offsets.iter().filter(|p| p.y.abs() < 1e-6).count();
            assert_eq!(
                (vertical_tips, horizontal_tips),
                match orientation {
                    HexOrientation::Pointy => (2, 0),
                    HexOrientation::Flat => (0, 2),
                }
            );
        }
    }

    #[test]
    #[should_panic(expected = "even row count")]
    fn pointy_rejects_odd_height() {
        HexBoard::new(6, 5, HexOrientation::Pointy);
    }

    #[test]
    #[should_panic(expected = "even column count")]
    fn flat_rejects_odd_width() {
        HexBoard::new(5, 6, HexOrientation::Flat);
    }
}
