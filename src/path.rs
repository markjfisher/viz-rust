//! Parametric centerlines and closed, approximately arc-length sampled frames.
//! Coordinates follow the old engine's XZ-plane convention: (x, y, z) -> (x, -z, y).
use anyhow::{Result, ensure};
use glam::{Quat, Vec3};
use std::f32::consts::TAU;

pub trait ParametricPath {
    fn point(&self, t: f32) -> Vec3;
    fn period(&self) -> f32 {
        TAU
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PathKind {
    Trefoil,
    TorusKnot,
    Decorated,
    Epitrochoid,
    ThreeFactor,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Decoration {
    FourB,
    SevenA,
    SevenB,
    #[default]
    TenB,
    ElevenC,
}
impl Decoration {
    pub const ALL: [Self; 5] = [
        Self::FourB,
        Self::SevenA,
        Self::SevenB,
        Self::TenB,
        Self::ElevenC,
    ];
    pub fn name(self) -> &'static str {
        match self {
            Self::FourB => "4b",
            Self::SevenA => "7a",
            Self::SevenB => "7b",
            Self::TenB => "10b",
            Self::ElevenC => "11c",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PathSettings {
    pub kind: PathKind,
    pub scale: f32,
    pub p: u32,
    pub q: u32,
    pub major: f32,
    pub minor: f32,
    pub a: u32,
    pub b: u32,
    pub c: f32,
    pub frequency_c: u32,
    pub decoration: Decoration,
}

impl PathSettings {
    pub fn new(kind: PathKind) -> Self {
        Self {
            kind,
            scale: match kind {
                PathKind::Trefoil => 1.0,
                PathKind::Epitrochoid => 0.6,
                _ => 3.0,
            },
            p: 3,
            q: 7,
            major: 1.0,
            minor: 0.2,
            a: if kind == PathKind::Epitrochoid { 5 } else { 2 },
            b: if kind == PathKind::Epitrochoid { 1 } else { 5 },
            c: 3.5,
            frequency_c: 4,
            decoration: Decoration::TenB,
        }
    }

    pub fn validate(&self) -> Result<()> {
        ensure!(
            self.scale.is_finite() && self.scale > 0.0,
            "Path scale must be positive"
        );
        match self.kind {
            PathKind::TorusKnot => {
                ensure!(
                    self.p > 0 && self.q > 0 && self.p <= 32 && self.q <= 32,
                    "p and q must be in 1–32"
                );
                ensure!(
                    gcd(self.p, self.q) == 1,
                    "p and q must be coprime for a single closed knot"
                );
                ensure!(
                    self.major.is_finite()
                        && self.minor.is_finite()
                        && self.major > self.minor
                        && self.minor > 0.0,
                    "Path radii must satisfy major > minor > 0"
                );
            }
            PathKind::Epitrochoid => {
                ensure!(
                    (1..=8).contains(&self.a) && (1..=8).contains(&self.b),
                    "a and b must be integers in 1–8 for a closed path"
                );
                ensure!(
                    self.c.is_finite() && self.c > 0.0,
                    "Pen offset c must be positive"
                );
            }
            PathKind::ThreeFactor => {
                ensure!(
                    (1..=12).contains(&self.a)
                        && (1..=12).contains(&self.b)
                        && (1..=12).contains(&self.frequency_c),
                    "Frequencies must be integers in 1–12"
                );
            }
            _ => {}
        }
        Ok(())
    }
}

fn gcd(mut a: u32, mut b: u32) -> u32 {
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a
}

impl ParametricPath for PathSettings {
    fn period(&self) -> f32 {
        if self.kind == PathKind::Epitrochoid {
            TAU * (self.b / gcd(self.a, self.b)) as f32
        } else {
            TAU
        }
    }
    fn point(&self, t: f32) -> Vec3 {
        let (x, y, z) = match self.kind {
            PathKind::Trefoil => (
                t.sin() + 2.0 * (2.0 * t).sin(),
                t.cos() - 2.0 * (2.0 * t).cos(),
                -(3.0 * t).sin(),
            ),
            PathKind::TorusKnot => {
                let p = self.p as f32 * t;
                let q = self.q as f32 * t;
                let r = self.major + self.minor * q.cos();
                (r * p.cos(), r * p.sin(), self.minor * q.sin())
            }
            PathKind::ThreeFactor => {
                let a = self.a as f32 * t;
                let b = self.b as f32 * t;
                let c = self.frequency_c as f32 * t;
                (
                    a.cos() + b.cos() / 2.0 + c.sin() / 3.0,
                    a.sin() + b.sin() / 2.0 + c.cos() / 3.0,
                    (3.0 * t).sin(),
                )
            }
            PathKind::Epitrochoid => {
                let a = self.a as f32;
                let b = self.b as f32;
                let f = (a / b + 1.0) * t;
                (
                    (a + b) * t.cos() - self.c * f.cos(),
                    (a + b) * t.sin() - self.c * f.sin(),
                    2.0 * (a * t).sin(),
                )
            }
            PathKind::Decorated => match self.decoration {
                Decoration::FourB => {
                    let r = 1.0 + 0.45 * (3.0 * t).cos() + 0.4 * (9.0 * t).cos();
                    (
                        (2.0 * t).cos() * r,
                        (2.0 * t).sin() * r,
                        0.2 * (9.0 * t).sin(),
                    )
                }
                Decoration::SevenA => {
                    let r = 1.0 + 0.4 * (7.0 * t).cos() + 0.485 * (9.0 * t).cos();
                    (
                        (2.0 * t).cos() * r,
                        (2.0 * t).sin() * r,
                        0.3 * (9.0 * t).sin(),
                    )
                }
                Decoration::SevenB => {
                    let r = 1.0 + 0.475 * (4.0 * t).cos() + 0.35 * (7.0 * t).cos();
                    (
                        (2.0 * t).cos() * r,
                        1.55 * (2.0 * t).sin() * r,
                        0.3 * (7.0 * t).sin(),
                    )
                }
                Decoration::TenB => {
                    let r = (2.0 * t).cos() - 0.35 * (4.0 * t).cos();
                    (
                        1.31 * (3.0 * t).cos() * (1.0 + 0.5 * r),
                        (3.0 * t).sin() * (1.0 + 0.85 * r),
                        0.2 * (8.0 * t).sin(),
                    )
                }
                Decoration::ElevenC => {
                    let r = 1.0 + 0.65 * ((2.0 * t).cos() + 0.36 * (5.0 * t).cos());
                    (
                        (3.0 * t).cos() * r,
                        (3.0 * t).sin() * r,
                        0.2 * (5.0 * t).sin(),
                    )
                }
            },
        };
        Vec3::new(x, -z, y) * self.scale
    }
}

#[derive(Clone, Copy, Debug)]
pub struct PathFrame {
    pub center: Vec3,
    pub tangent: Vec3,
    pub normal: Vec3,
}

/// Parallel transport avoids Frenet-frame flips at inflections. Residual twist
/// is distributed around the loop so u=0 and u=1 have exactly the same frame.
pub struct ClosedPath {
    frames: Vec<PathFrame>,
    pub bounding_radius: f32,
}

impl ClosedPath {
    pub fn new(equation: &impl ParametricPath) -> Result<Self> {
        const DENSE: usize = 8192;
        const SEGMENTS: usize = 4096;
        let period = equation.period();
        ensure!(period.is_finite() && period > 0.0, "Invalid path period");
        let mut dense: Vec<_> = (0..=DENSE)
            .map(|i| equation.point(period * i as f32 / DENSE as f32))
            .collect();
        ensure!(
            dense.iter().all(|p| p.is_finite()),
            "Path contains non-finite coordinates"
        );
        let radius = dense.iter().map(|p| p.length()).fold(0.0_f32, f32::max);
        ensure!(
            dense[0].distance(dense[DENSE]) < 0.001 * radius.max(1.0),
            "Path equation must form a closed loop"
        );
        dense[DENSE] = dense[0];
        let mut lengths = vec![0.0_f32; DENSE + 1];
        for i in 1..=DENSE {
            lengths[i] = lengths[i - 1] + dense[i].distance(dense[i - 1]);
        }
        let length = lengths[DENSE];
        ensure!(length.is_finite() && length > 1e-4, "Path has no length");
        let mut centers = Vec::with_capacity(SEGMENTS);
        let mut cursor = 1;
        for i in 0..SEGMENTS {
            let distance = length * i as f32 / SEGMENTS as f32;
            while cursor < DENSE && lengths[cursor] < distance {
                cursor += 1;
            }
            let span = lengths[cursor] - lengths[cursor - 1];
            ensure!(span > 0.0, "Path has a degenerate segment");
            centers.push(
                dense[cursor - 1].lerp(dense[cursor], (distance - lengths[cursor - 1]) / span),
            );
        }
        let tangents: Vec<_> = (0..SEGMENTS)
            .map(|i| {
                (centers[(i + 1) % SEGMENTS] - centers[(i + SEGMENTS - 1) % SEGMENTS])
                    .normalize_or_zero()
            })
            .collect();
        ensure!(
            tangents.iter().all(|t| t.length_squared() > 0.9),
            "Path has an undefined tangent"
        );
        let reference = if tangents[0].y.abs() < 0.9 {
            Vec3::Y
        } else {
            Vec3::X
        };
        let first_normal = (reference - tangents[0] * reference.dot(tangents[0])).normalize();
        let mut normal = first_normal;
        let mut frames = Vec::with_capacity(SEGMENTS + 1);
        for i in 0..SEGMENTS {
            if i > 0 {
                normal = Quat::from_rotation_arc(tangents[i - 1], tangents[i]) * normal;
            }
            normal = (normal - tangents[i] * normal.dot(tangents[i])).normalize();
            frames.push(PathFrame {
                center: centers[i],
                tangent: tangents[i],
                normal,
            });
        }
        let end_normal = Quat::from_rotation_arc(tangents[SEGMENTS - 1], tangents[0]) * normal;
        let correction = tangents[0]
            .dot(end_normal.cross(first_normal))
            .atan2(end_normal.dot(first_normal));
        for (i, frame) in frames.iter_mut().enumerate() {
            frame.normal =
                Quat::from_axis_angle(frame.tangent, correction * i as f32 / SEGMENTS as f32)
                    * frame.normal;
        }
        frames.push(frames[0]);
        Ok(Self {
            frames,
            bounding_radius: radius,
        })
    }

    pub fn sample(&self, u: f32) -> PathFrame {
        let count = self.frames.len() - 1;
        let position = u.rem_euclid(1.0) * count as f32;
        let i = (position as usize).min(count - 1);
        let fraction = position - i as f32;
        let a = self.frames[i];
        let b = self.frames[i + 1];
        let tangent = a.tangent.lerp(b.tangent, fraction).normalize();
        let normal = a.normal.lerp(b.normal, fraction);
        PathFrame {
            center: a.center.lerp(b.center, fraction),
            tangent,
            normal: (normal - tangent * normal.dot(tangent)).normalize(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn original_equations_and_non_unit_epitrochoid_period() {
        let trefoil = PathSettings::new(PathKind::Trefoil);
        assert_eq!(trefoil.point(0.0), Vec3::new(0.0, 0.0, -1.0));
        let mut epi = PathSettings::new(PathKind::Epitrochoid);
        epi.b = 3;
        assert!((epi.period() - 3.0 * TAU).abs() < 1e-5);
        assert!(epi.point(0.0).distance(epi.point(epi.period())) < 1e-4);
    }
    #[test]
    fn transported_frames_are_orthonormal_and_close_without_a_flip() {
        for kind in [
            PathKind::Trefoil,
            PathKind::TorusKnot,
            PathKind::Decorated,
            PathKind::Epitrochoid,
            PathKind::ThreeFactor,
        ] {
            let path = ClosedPath::new(&PathSettings::new(kind)).unwrap();
            for i in 0..=1000 {
                let a = path.sample(i as f32 / 1000.0);
                let b = path.sample(i as f32 / 1000.0 + 1e-5);
                assert!(a.center.is_finite() && a.normal.is_finite());
                assert!((a.normal.length() - 1.0).abs() < 1e-5);
                assert!(a.normal.dot(a.tangent).abs() < 1e-5);
                assert!(a.normal.dot(b.normal) > 0.99);
            }
            assert!(path.sample(-1e-6).normal.dot(path.sample(1e-6).normal) > 0.999);
            assert_eq!(path.sample(0.0).center, path.sample(1.0).center);
        }
    }
    #[test]
    fn invalid_knots_are_rejected() {
        let mut config = PathSettings::new(PathKind::TorusKnot);
        config.p = 3;
        config.q = 6;
        assert!(config.validate().is_err());
        config.q = 7;
        config.minor = config.major;
        assert!(config.validate().is_err());
    }
}
