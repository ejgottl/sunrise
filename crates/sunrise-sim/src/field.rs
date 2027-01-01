//! What stands around the launch site: trees, light poles and a power line.
//!
//! Everything is made of rods with round ends, upright or not, because it is quick to work out how
//! far a point is from one. The origin is the middle of a soccer field that runs from west to east.

use crate::params::Params;
use glam::{DVec2, DVec3};

/// Half the length and width of the soccer field. 100 by 64 m, a common size.
pub const PITCH_HALF_M: [f64; 2] = [50.0, 32.0];
/// How far the person goes from the middle: just past the lines, short of the poles and the trees.
pub const WALK_HALF_M: [f64; 2] = [53.0, 34.5];
/// Where they can be asked to launch from.
const LAUNCH_HALF_M: [f64; 2] = [50.0, 34.0];
/// The mouth of the balloon is at the edge of this at the start, at the upwind end. The builder wants
/// about a soccer field of open space downwind.
const SITE_HALF_M: [f64; 2] = [38.0, 22.0];
/// A held balloon never gets as high as anything above this.
const HIGH_M: f64 = 18.0;
/// The trees stand on a rectangle around it.
const TREES_HALF_M: [f64; 2] = [61.0, 43.0];
const TREE_APART_M: f64 = 8.5;
/// From the builder: 20 to 30 feet.
const TREE_HEIGHT_M: [f64; 2] = [6.1, 9.1];
/// Guess: 60 feet, beside the long sides.
const POLE_HEIGHT_M: f64 = 18.3;
const POLES_M: [[f64; 2]; 4] = [[-28.0, -36.5], [28.0, -36.5], [-28.0, 36.5], [28.0, 36.5]];
/// From the builder: up to 200 m away, and 75 to 100 feet tall. East, where the wind blows to at
/// first, is a guess. It runs from north to south.
pub const POWER_LINE_EAST_M: f64 = 200.0;
pub const TOWER_HEIGHT_M: f64 = 30.5;
pub const TOWERS_APART_M: f64 = 110.0;
/// Towers on either side of the one nearest to the field. Enough that no balloon gets past the end.
const TOWERS_EACH_WAY: i32 = 5;
/// The nearest tower is not straight ahead, so that the wires are.
const FIRST_TOWER_NORTH_M: f64 = 55.0;
/// Wires hang from the ends of the arms, and one runs along the top.
pub const ARM_HALF_M: f64 = 4.5;
pub const ARM_DROP_M: f64 = 4.0;
const SAG_M: f64 = 3.5;
const WIRE_PIECES: usize = 12;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Tree,
    LightPole,
    PowerLine,
}

/// A rod with round ends.
#[derive(Clone, Copy, Debug)]
pub struct Rod {
    pub kind: Kind,
    pub a: DVec3,
    pub b: DVec3,
    pub radius_m: f64,
}

#[derive(Clone, Copy, Debug)]
pub struct Tree {
    pub foot: DVec3,
    pub height_m: f64,
    /// Of the crown.
    pub radius_m: f64,
}

impl Tree {
    /// Ends of the middle line of the crown.
    pub fn crown(&self) -> [DVec3; 2] {
        let low = 0.28 * self.height_m + self.radius_m;
        let high = (self.height_m - self.radius_m).max(low);
        [low, high].map(|z| self.foot + DVec3::Z * z)
    }
}

/// Always the same number from 0 to 1 for the same input.
fn scatter(n: usize, salt: f64) -> f64 {
    ((n as f64 * 12.9898 + salt * 78.233).sin() * 43_758.547).rem_euclid(1.0)
}

/// The nearest place to this one that the balloon can be walked to.
pub fn launch_place(place: DVec2) -> DVec3 {
    let most = DVec2::from(LAUNCH_HALF_M);
    place.clamp(-most, most).extend(0.0)
}

/// How far it is from here, this way, to the edge of a rectangle around the origin.
fn to_edge_m(from: DVec3, way: DVec3, half_m: [f64; 2]) -> f64 {
    let along = |from: f64, way: f64, half_m: f64| {
        if way == 0.0 {
            f64::INFINITY
        } else {
            half_m / way.abs() - from / way
        }
    };
    along(from.x, way.x, half_m[0]).min(along(from.y, way.y, half_m[1]))
}

/// Where the mouth of the balloon lies at the start, with the wind from this way.
pub fn site(upwind: DVec3) -> DVec3 {
    upwind * to_edge_m(DVec3::ZERO, upwind, SITE_HALF_M)
}

/// How far the balloon can be walked this way from here.
pub fn room_m(from: DVec3, way: DVec3) -> f64 {
    to_edge_m(from, way, LAUNCH_HALF_M).max(0.0)
}

/// What is within `reach_m` of the straight line between two places, seen from above, and is not behind
/// someone who goes this way. Leaves out what hangs high up.
pub fn in_the_way(rods: &[Rod], from: DVec3, to: DVec3, way: DVec3, reach_m: f64) -> Option<Kind> {
    let flat = |p: DVec3| p.truncate();
    let line = flat(to - from);
    rods.iter()
        .filter(|rod| rod.a.z.min(rod.b.z) < HIGH_M && (rod.a - from).dot(way) > 0.0)
        .find(|rod| {
            let t =
                (flat(rod.a - from).dot(line) / line.length_squared().max(1e-12)).clamp(0.0, 1.0);
            flat(rod.a - from).distance(line * t) - rod.radius_m < reach_m
        })
        .map(|rod| rod.kind)
}

pub fn trees() -> Vec<Tree> {
    let [x, y] = TREES_HALF_M;
    let corners = [[-x, -y], [x, -y], [x, y], [-x, y]].map(|[x, y]| DVec3::new(x, y, 0.0));
    let mut trees = Vec::new();
    for side in 0..4 {
        let (from, to) = (corners[side], corners[(side + 1) % 4]);
        let count = (from.distance(to) / TREE_APART_M).round() as usize;
        for i in 0..count {
            let n = trees.len() + 1;
            let height_m =
                TREE_HEIGHT_M[0] + (TREE_HEIGHT_M[1] - TREE_HEIGHT_M[0]) * scatter(n, 1.0);
            let aside = DVec3::new(scatter(n, 2.0) - 0.5, scatter(n, 3.0) - 0.5, 0.0);
            trees.push(Tree {
                foot: from.lerp(to, i as f64 / count as f64) + 4.0 * aside,
                height_m,
                radius_m: height_m * (0.24 + 0.07 * scatter(n, 4.0)),
            });
        }
    }
    trees
}

/// Foot and top of each light pole.
pub fn light_poles() -> [[DVec3; 2]; 4] {
    POLES_M.map(|[x, y]| [0.0, POLE_HEIGHT_M].map(|z| DVec3::new(x, y, z)))
}

/// The foot of every tower, from south to north.
pub fn towers() -> Vec<DVec3> {
    (-TOWERS_EACH_WAY..=TOWERS_EACH_WAY)
        .map(|i| {
            let north = FIRST_TOWER_NORTH_M + f64::from(i) * TOWERS_APART_M;
            DVec3::new(POWER_LINE_EAST_M, north, 0.0)
        })
        .collect()
}

/// Every wire, as the points along it. A hanging wire is close to a parabola.
pub fn wires() -> Vec<Vec<DVec3>> {
    let low = TOWER_HEIGHT_M - ARM_DROP_M;
    let ends = [
        DVec3::new(-ARM_HALF_M, 0.0, low),
        DVec3::new(ARM_HALF_M, 0.0, low),
        DVec3::new(0.0, 0.0, TOWER_HEIGHT_M),
    ];
    let towers = towers();
    ends.iter()
        .map(|&end| {
            let spans = towers.windows(2).flat_map(|t| {
                (0..WIRE_PIECES).map(move |i| {
                    let along = i as f64 / WIRE_PIECES as f64;
                    let sag = 4.0 * SAG_M * along * (1.0 - along);
                    t[0].lerp(t[1], along) + end - DVec3::Z * sag
                })
            });
            spans.chain([towers[towers.len() - 1] + end]).collect()
        })
        .collect()
}

/// Everything that can be hit.
pub fn obstacles(p: &Params) -> Vec<Rod> {
    let mut rods = Vec::new();
    let mut add = |kind, a, b, radius_m| {
        rods.push(Rod {
            kind,
            a,
            b,
            radius_m,
        })
    };
    for tree in trees() {
        let [low, high] = tree.crown();
        add(Kind::Tree, tree.foot, low, 0.15);
        add(Kind::Tree, low, high, tree.radius_m);
    }
    for [foot, top] in light_poles() {
        add(Kind::LightPole, foot, top, 0.15);
    }
    for foot in towers() {
        let top = foot + DVec3::Z * TOWER_HEIGHT_M;
        let arm = top - DVec3::Z * ARM_DROP_M;
        add(Kind::PowerLine, foot, top, 0.6);
        add(
            Kind::PowerLine,
            arm - DVec3::X * ARM_HALF_M,
            arm + DVec3::X * ARM_HALF_M,
            0.2,
        );
    }
    for wire in wires() {
        for piece in wire.windows(2) {
            add(Kind::PowerLine, piece[0], piece[1], 0.02);
        }
    }
    rods.retain(|rod| match rod.kind {
        Kind::Tree => p.trees,
        Kind::LightPole => p.light_poles,
        Kind::PowerLine => p.power_line,
    });
    rods
}

impl Rod {
    /// Distance from a point to the surface. Negative inside.
    pub fn distance_m(&self, p: DVec3) -> f64 {
        let along = self.b - self.a;
        let t = ((p - self.a).dot(along) / along.length_squared().max(1e-12)).clamp(0.0, 1.0);
        p.distance(self.a + along * t) - self.radius_m
    }
}

/// Nearest place the person can walk to.
pub fn walkable(p: DVec3) -> DVec3 {
    let [x, y] = WALK_HALF_M;
    DVec3::new(p.x.clamp(-x, x), p.y.clamp(-y, y), p.z)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_field_is_as_the_builder_described_it() {
        let trees = trees();
        assert!(trees.len() > 30);
        for tree in &trees {
            assert!((6.0..9.2).contains(&tree.height_m));
            let [low, high] = tree.crown();
            assert!(high.z + tree.radius_m <= tree.height_m + 0.3, "{tree:?}");
            assert!(low.z - tree.radius_m > 1.5);
            // Out of the person's way.
            assert!(walkable(tree.foot).distance(tree.foot) > tree.radius_m);
        }
        for rod in obstacles(&Params::assumed_launch()) {
            let height_m = rod.a.z.max(rod.b.z) + rod.radius_m;
            assert!(height_m < 31.5, "{rod:?}");
            if rod.kind == Kind::PowerLine {
                assert!(rod.a.x > 190.0);
            }
        }
        let lowest = wires().concat().iter().map(|p| p.z).fold(99.0, f64::min);
        assert!((22.0..24.0).contains(&lowest), "{lowest} m");
    }

    #[test]
    fn there_is_a_field_of_open_ground_downwind() {
        for (x, y, wanted_m) in [
            (1.0, 0.0, 90.0),
            (-1.0, 0.0, 90.0),
            (0.0, 1.0, 60.0),
            (0.6, 0.8, 70.0),
        ] {
            let way = DVec3::new(x, y, 0.0);
            let from = site(-way);
            let clear = |m: f64| {
                in_the_way(
                    &obstacles(&Params::assumed_launch()),
                    from,
                    from + way * m,
                    way,
                    3.0,
                )
            };
            assert!(
                clear(wanted_m - 5.0).is_none(),
                "{:?} within {wanted_m} m",
                clear(wanted_m)
            );
            assert!(clear(wanted_m + 25.0).is_some());
            assert!(room_m(from, -way) > 8.0);
        }
    }

    #[test]
    fn distance_to_a_rod() {
        let rod = Rod {
            kind: Kind::Tree,
            a: DVec3::ZERO,
            b: DVec3::Z * 4.0,
            radius_m: 1.0,
        };
        for (p, wanted) in [
            ([3.0, 0.0, 2.0], 2.0),
            ([0.0, 0.0, 7.0], 2.0),
            ([0.0, 0.0, 1.0], -1.0),
        ] {
            let d = rod.distance_m(DVec3::from_array(p));
            assert!((d - wanted).abs() < 1e-12, "{d} at {p:?}");
        }
    }
}
