//! Area of the balloon's shadow, which decides how much sunlight it catches.

use glam::DVec3;

const N: usize = 96;

/// Area of the outline of a triangle mesh seen from `towards_sun`, by filling a grid of cells.
/// Folds that shade each other are counted once.
pub fn shadow_area(points: &[DVec3], triangles: &[[u32; 3]], towards_sun: DVec3) -> f64 {
    let (u, v) = towards_sun.normalize().any_orthonormal_pair();
    let flat: Vec<(f64, f64)> = points.iter().map(|p| (p.dot(u), p.dot(v))).collect();
    let mut lo = (f64::INFINITY, f64::INFINITY);
    let mut hi = (f64::NEG_INFINITY, f64::NEG_INFINITY);
    for &(x, y) in &flat {
        lo = (lo.0.min(x), lo.1.min(y));
        hi = (hi.0.max(x), hi.1.max(y));
    }
    let cell = (hi.0 - lo.0).max(hi.1 - lo.1) / N as f64;
    assert!(
        cell.is_finite() && cell > 0.0,
        "cannot measure the shadow of a degenerate mesh"
    );

    let mut hit = [false; N * N];
    for t in triangles {
        let [a, b, c] = t.map(|i| {
            let (x, y) = flat[i as usize];
            ((x - lo.0) / cell, (y - lo.1) / cell)
        });
        let area = (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0);
        if area == 0.0 {
            continue;
        }
        let first = |m: f64| (m - 0.5).ceil().max(0.0) as usize;
        let last = |m: f64| (((m - 0.5).floor() + 1.0).max(0.0) as usize).min(N);
        for j in first(a.1.min(b.1).min(c.1))..last(a.1.max(b.1).max(c.1)) {
            for i in first(a.0.min(b.0).min(c.0))..last(a.0.max(b.0).max(c.0)) {
                let (x, y) = (i as f64 + 0.5, j as f64 + 0.5);
                let side = |p: (f64, f64), q: (f64, f64)| {
                    ((q.0 - p.0) * (y - p.1) - (q.1 - p.1) * (x - p.0)) * area
                };
                if side(a, b) >= 0.0 && side(b, c) >= 0.0 && side(c, a) >= 0.0 {
                    hit[j * N + i] = true;
                }
            }
        }
    }
    hit.iter().filter(|h| **h).count() as f64 * cell * cell
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{envelope::Envelope, params::Params};

    #[test]
    fn full_balloon_is_a_sphere_and_shades_a_disc() {
        let p = Params::assumed_launch();
        let e = Envelope::new(&p);
        let r = 0.5 * p.diameter_m;
        let pi = std::f64::consts::PI;
        assert!((e.full_volume_m3 / (4.0 / 3.0 * pi * r.powi(3)) - 1.0).abs() < 0.015);
        // The hoop's opening takes a small cap off the sphere.
        let cap = 2.0 * pi * r * (r - (r * r - p.hoop_radius_m().powi(2)).sqrt());
        assert!((e.film_area_m2 / (4.0 * pi * r * r - cap) - 1.0).abs() < 0.01);
        for sun in [DVec3::Z, DVec3::X, DVec3::new(0.3, -0.5, 0.7)] {
            let area = shadow_area(&e.full_shape, &e.film, sun);
            assert!(
                (area / (pi * r * r) - 1.0).abs() < 0.015,
                "{area} m2 towards {sun}"
            );
        }
    }
}
