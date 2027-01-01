//! What stands still: the trees, light poles and goals around the soccer field, and the power line.
//! It is turned into triangles once, in world coordinates.

use crate::shapes::{LEAVES, Shapes, WIRE};
use glam::{DVec3, Vec3, Vec4};
use sunrise_sim::field::{self, Tree};

const BARK: Vec4 = Vec4::new(0.12, 0.085, 0.055, 0.0);
const STEEL: Vec4 = Vec4::new(0.34, 0.36, 0.38, 0.15);
const LAMP: Vec4 = Vec4::new(0.75, 0.77, 0.78, 0.5);
const GOAL: Vec4 = Vec4::new(0.85, 0.85, 0.85, 0.3);
const CABLE: Vec4 = Vec4::new(0.05, 0.05, 0.055, WIRE);
/// Below the soil, so that nothing floats.
const ROOT: DVec3 = DVec3::new(0.0, 0.0, -0.1);
const BLOBS: usize = 7;

fn tree(shapes: &mut Shapes, tree: &Tree, n: usize) {
    let [low, high] = tree.crown();
    let thick = 0.02 * tree.height_m as f32;
    let trunk = [
        ((tree.foot + ROOT).as_vec3(), thick * 1.3),
        ((tree.foot + DVec3::Z * 0.6).as_vec3(), thick),
        (high.as_vec3(), 0.3 * thick),
    ];
    shapes.tube(&trunk, 8, |_| BARK);
    // Lumps of leaves inside the crown that things bump into, or a little outside it.
    let shade = (n as f32 * 1.7).sin();
    let color = Vec4::new(0.060 + 0.014 * shade, 0.115 + 0.018 * shade, 0.030, LEAVES);
    let radius = tree.radius_m as f32;
    for i in 0..BLOBS {
        let angle = 2.4 * i as f32 + n as f32;
        let up = i as f32 / (BLOBS - 1) as f32;
        let out = 0.48 * radius * (1.0 - 0.75 * up * up) * f32::from(i > 0);
        let middle = low.as_vec3().lerp(high.as_vec3(), up)
            + Vec3::new(
                out * angle.cos(),
                out * angle.sin(),
                radius * (0.5 * up - 0.3),
            );
        let size = radius * (0.66 - 0.12 * up + 0.06 * (3.0 * angle).sin());
        shapes.lump(middle, size, angle, color);
    }
}

fn light_pole(shapes: &mut Shapes, [foot, top]: [DVec3; 2]) {
    let ends = [((foot + ROOT).as_vec3(), 0.16), (top.as_vec3(), 0.09)];
    shapes.tube(&ends, 10, |_| STEEL);
    // Two rows of lamps, facing the field.
    let inwards = Vec3::new(0.0, -(foot.y.signum() as f32), 0.0);
    for row in [0.0, 0.7] {
        let arm = top.as_vec3() - Vec3::Z * row;
        let end = Vec3::X * 1.5;
        shapes.tube(&[(arm - end, 0.05), (arm + end, 0.05)], 6, |_| STEEL);
        for i in 0..4 {
            let at = arm + Vec3::X * (0.8 * i as f32 - 1.2);
            let to = at + inwards * 0.3 - Vec3::Z * 0.15;
            shapes.tube(&[(at, 0.12), (to, 0.2), (to, 0.001)], 8, |_| LAMP);
        }
    }
}

fn tower(shapes: &mut Shapes, foot: DVec3) {
    let height = field::TOWER_HEIGHT_M as f32;
    let foot = (foot + ROOT).as_vec3();
    // Half the width between the legs, by height.
    let half = |up: f32| 2.4 * (1.0 - up) + 0.35 * up;
    let corner = |up: f32, k: usize| {
        let (x, y) = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)][k % 4];
        foot + Vec3::new(x * half(up), y * half(up), up * height)
    };
    const FLOORS: usize = 7;
    for k in 0..4 {
        shapes.tube(&[(corner(0.0, k), 0.13), (corner(1.0, k), 0.09)], 4, |_| {
            STEEL
        });
        for floor in 0..FLOORS {
            // Closer together towards the top.
            let up = |i: usize| 1.0 - (1.0 - i as f32 / FLOORS as f32).powf(1.3);
            let (from, to) = (up(floor), up(floor + 1));
            for (a, b) in [(k, k + 1), (k + 1, k)] {
                let brace = [(corner(from, a), 0.05), (corner(to, b), 0.05)];
                shapes.tube(&brace, 4, |_| STEEL);
            }
        }
    }
    let arm = foot + Vec3::Z * (height - field::ARM_DROP_M as f32);
    let end = Vec3::X * field::ARM_HALF_M as f32;
    let top = arm + Vec3::Z * 1.3;
    for side in [-end, end] {
        shapes.tube(&[(arm, 0.1), (arm + side, 0.08)], 4, |_| STEEL);
        shapes.tube(&[(top, 0.08), (arm + side, 0.06)], 4, |_| STEEL);
    }
}

pub fn build() -> Shapes {
    let mut shapes = Shapes::default();
    for (n, t) in field::trees().iter().enumerate() {
        tree(&mut shapes, t, n);
    }
    for pole in field::light_poles() {
        light_pole(&mut shapes, pole);
    }
    for goal in field::goals() {
        for ends in goal.windows(2) {
            let [a, b] = [ends[0], ends[1]].map(|p| p.as_vec3());
            shapes.capsule(a, b, 0.06, 0.06, GOAL);
        }
    }
    for foot in field::towers() {
        tower(&mut shapes, foot);
    }
    for wire in field::wires() {
        let path: Vec<_> = wire.iter().map(|p| (p.as_vec3(), 0.02)).collect();
        shapes.tube(&path, 4, |_| CABLE);
    }
    shapes
}
