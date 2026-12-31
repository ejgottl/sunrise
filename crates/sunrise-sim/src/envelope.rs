//! The balloon's film as a triangle mesh: a sphere whose bottom is a short, wide neck.
//!
//! The neck film is wide enough to be held open while filling, and is gathered when tied. With
//! the neck gathered, the full balloon is a sphere.

use crate::params::Params;
use glam::DVec3;

/// Rings of points from the crown (top) down to the mouth.
pub const RINGS: usize = 28;
/// Points around each ring.
pub const SEGMENTS: usize = 40;
/// Number of film points: the crown and all the rings.
pub const POINTS: usize = 1 + RINGS * SEGMENTS;

/// Two points that the film keeps from moving further apart than `rest_m`.
#[derive(Clone, Copy, Debug)]
pub struct Edge {
    pub a: u32,
    pub b: u32,
    pub rest_m: f64,
    /// Inverse stiffness, m/N.
    pub compliance: f64,
}

pub struct Envelope {
    /// Shape when full, centred on the origin with the crown up.
    pub full_shape: Vec<DVec3>,
    /// Film triangles, wound so that normals point outwards.
    pub film: Vec<[u32; 3]>,
    /// Imaginary lid over the mouth. Makes the surface closed so it has a volume.
    pub lid: Vec<[u32; 3]>,
    pub edges: Vec<Edge>,
    /// Edges around the mouth, by index into `edges`. These shrink when it is tied.
    pub mouth_edges: std::ops::Range<usize>,
    /// Pairs two apart, used to keep folds from being sharper than the mesh can show.
    pub fold_pairs: Vec<Edge>,
    pub film_area_per_point_m2: Vec<f64>,
    pub film_area_m2: f64,
    pub full_volume_m3: f64,
}

/// Index of a film point. Ring 0 is just below the crown and ring `RINGS - 1` is the mouth.
pub fn point(ring: usize, segment: usize) -> u32 {
    (1 + ring * SEGMENTS + segment % SEGMENTS) as u32
}

pub fn mouth_points() -> std::ops::Range<usize> {
    1 + (RINGS - 1) * SEGMENTS..POINTS
}

impl Envelope {
    pub fn new(p: &Params) -> Self {
        let r = 0.5 * p.diameter_m;
        let mouth_angle = std::f64::consts::PI - (p.tied_radius_m() / r).asin();
        let mut full_shape = vec![DVec3::Z * r];
        for ring in 0..RINGS {
            let theta = mouth_angle * (ring + 1) as f64 / RINGS as f64;
            for s in 0..SEGMENTS {
                let phi = std::f64::consts::TAU * s as f64 / SEGMENTS as f64;
                full_shape.push(
                    r * DVec3::new(
                        theta.sin() * phi.cos(),
                        theta.sin() * phi.sin(),
                        theta.cos(),
                    ),
                );
            }
        }

        let mut film = Vec::new();
        for s in 0..SEGMENTS {
            film.push([0, point(0, s), point(0, s + 1)]);
            for ring in 0..RINGS - 1 {
                let [a, b] = [point(ring, s), point(ring, s + 1)];
                let [c, d] = [point(ring + 1, s), point(ring + 1, s + 1)];
                // Alternate the diagonal so the mesh has no preferred twist.
                if (ring + s) % 2 == 0 {
                    film.extend([[a, c, d], [a, d, b]]);
                } else {
                    film.extend([[a, c, b], [b, c, d]]);
                }
            }
        }
        let rim = RINGS - 1;
        let lid = (1..SEGMENTS - 1)
            .map(|s| [point(rim, 0), point(rim, s + 1), point(rim, s)])
            .collect::<Vec<_>>();

        // How much wider the film is than the gathered shape at each point: 1 except in the neck.
        let widening = |i: u32| {
            let q = full_shape[i as usize];
            let radius = q.truncate().length();
            if q.z < 0.0 && radius < p.mouth_radius_m() {
                p.mouth_radius_m() / radius
            } else {
                1.0
            }
        };
        let edge = |a: u32, b: u32, stiffness: f64| {
            let (pa, pb) = (full_shape[a as usize], full_shape[b as usize]);
            // Split into the part around the ring and the part along the balloon.
            let (ra, rb) = (pa.truncate().length(), pb.truncate().length());
            let along = (pa.z - pb.z).hypot(ra - rb);
            let around = (pa.distance_squared(pb) - along * along).max(0.0).sqrt();
            let rest_m = along.hypot(around * 0.5 * (widening(a) + widening(b)));
            Edge {
                a,
                b,
                rest_m,
                compliance: 1.0 / stiffness,
            }
        };
        let mut edges = Vec::new();
        for s in 0..SEGMENTS {
            edges.push(edge(0, point(0, s), p.film_stiffness_n_m));
            for ring in 0..RINGS - 1 {
                edges.push(edge(
                    point(ring, s),
                    point(ring + 1, s),
                    p.film_stiffness_n_m,
                ));
                edges.push(edge(
                    point(ring, s),
                    point(ring, s + 1),
                    p.film_stiffness_n_m,
                ));
                edges.push(edge(
                    point(ring, s),
                    point(ring + 1, s + 1),
                    p.film_stiffness_n_m,
                ));
                edges.push(edge(
                    point(ring, s + 1),
                    point(ring + 1, s),
                    p.film_stiffness_n_m,
                ));
            }
        }
        let mouth_start = edges.len();
        edges.extend(
            (0..SEGMENTS).map(|s| edge(point(rim, s), point(rim, s + 1), p.film_stiffness_n_m)),
        );

        let mut fold_pairs = Vec::new();
        for s in 0..SEGMENTS {
            fold_pairs.push(edge(0, point(1, s), FOLD_STIFFNESS_N_M));
            for ring in 0..RINGS {
                if ring + 2 < RINGS {
                    fold_pairs.push(edge(point(ring, s), point(ring + 2, s), FOLD_STIFFNESS_N_M));
                }
                // Not around the neck, which has to gather when it is tied.
                if ring + 5 < RINGS {
                    fold_pairs.push(edge(point(ring, s), point(ring, s + 2), FOLD_STIFFNESS_N_M));
                }
            }
        }

        let mut film_area_per_point_m2 = vec![0.0; POINTS];
        for t in &film {
            let area = area_vector(&full_shape, t).length();
            t.iter()
                .for_each(|&i| film_area_per_point_m2[i as usize] += area / 3.0);
        }
        let film_area_m2 = film_area_per_point_m2.iter().sum();
        let full_volume_m3 = volume(&full_shape, film.iter().chain(&lid));
        Self {
            mouth_edges: mouth_start..edges.len(),
            full_shape,
            film,
            lid,
            edges,
            fold_pairs,
            film_area_per_point_m2,
            film_area_m2,
            full_volume_m3,
        }
    }

    pub fn closed_surface(&self) -> impl Iterator<Item = &[u32; 3]> {
        self.film.iter().chain(&self.lid)
    }
}

/// Numerical, not physical: real film barely resists folding, but folds finer than the mesh
/// cannot be represented and would show up as spikes.
const FOLD_STIFFNESS_N_M: f64 = 0.4;

/// Outward normal with length equal to the triangle's area.
pub fn area_vector(points: &[DVec3], t: &[u32; 3]) -> DVec3 {
    let [a, b, c] = t.map(|i| points[i as usize]);
    0.5 * (b - a).cross(c - a)
}

/// Volume enclosed by a closed surface.
pub fn volume<'a>(points: &[DVec3], surface: impl Iterator<Item = &'a [u32; 3]>) -> f64 {
    // Measured from a point on the surface, to avoid cancellation far from the origin.
    let o = points[0];
    surface
        .map(|t| {
            let [a, b, c] = t.map(|i| points[i as usize] - o);
            a.dot(b.cross(c)) / 6.0
        })
        .sum()
}
