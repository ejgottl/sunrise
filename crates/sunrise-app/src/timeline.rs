//! Going back to an earlier moment of the launch, and playing it again.
//!
//! The same inputs always give the same launch. So it is enough to keep a copy of everything now and
//! then, and every change to the controls: from any copy, the rest can be worked out again.

use crate::stage::Stage;
use sunrise_sim::{Controls, Phase};

/// Copies are this many steps apart, 5 s, until there are `MOST` of them. Each takes about 0.2 MB.
const APART: u64 = 300;
const MOST: usize = 300;

/// Everything a person can change while the launch runs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Inputs {
    pub controls: Controls,
    pub wind_from_deg: f64,
}

struct Change {
    step: u64,
    inputs: Inputs,
    let_go: bool,
}

pub struct Timeline {
    moments: Vec<(u64, Stage)>,
    apart: u64,
    changes: Vec<Change>,
    now: u64,
    end: u64,
}

impl Timeline {
    pub fn new(stage: &Stage, inputs: Inputs) -> Self {
        Self {
            moments: vec![(0, stage.clone())],
            apart: APART,
            changes: vec![Change {
                step: 0,
                inputs,
                let_go: false,
            }],
            now: 0,
            end: 0,
        }
    }

    pub fn now(&self) -> u64 {
        self.now
    }

    /// The furthest step reached so far.
    pub fn end(&self) -> u64 {
        self.end
    }

    /// Advances the launch by one step, with the changes that were made at this point, if any.
    pub fn step(&mut self, stage: &mut Stage, inputs: &mut Inputs) {
        if stage.world.readout().phase == Phase::Finished {
            return;
        }
        if let Some(change) = self.changes.iter().find(|c| c.step == self.now) {
            *inputs = change.inputs;
            if change.let_go {
                stage.world.release();
            }
        }
        stage.step(&inputs.controls);
        self.now += 1;
        if self.now > self.end {
            self.end = self.now;
            if self.now.is_multiple_of(self.apart) {
                self.keep(stage);
            }
        }
    }

    /// Notes a change made now. What came after it before no longer follows, so it is forgotten.
    pub fn change(&mut self, inputs: Inputs, let_go: bool) {
        let replaying = self.now < self.end;
        let before = self.changes.iter().find(|c| c.step == self.now);
        let let_go = let_go || !replaying && before.is_some_and(|c| c.let_go);
        self.changes.retain(|c| c.step < self.now);
        self.moments.retain(|m| m.0 <= self.now);
        self.end = self.now;
        self.changes.push(Change {
            step: self.now,
            inputs,
            let_go,
        });
    }

    /// Goes to the kept moment nearest to a step. The camera stays as it is.
    pub fn go_to(&mut self, step: u64, stage: &mut Stage, inputs: &mut Inputs) {
        if self.now == self.end && self.moments.last().is_none_or(|m| m.0 != self.now) {
            self.keep(stage); // to be able to come back to exactly here
        }
        let (at, kept) = self
            .moments
            .iter()
            .min_by_key(|m| m.0.abs_diff(step))
            .expect("the start is always kept");
        let camera = stage.camera;
        *stage = kept.clone();
        stage.camera = camera;
        self.now = *at;
        *inputs = self
            .changes
            .iter()
            .rfind(|c| c.step <= self.now)
            .expect("the first inputs are always kept")
            .inputs;
    }

    fn keep(&mut self, stage: &Stage) {
        self.moments.push((self.now, stage.clone()));
        if self.moments.len() > MOST {
            self.apart *= 2;
            let mut i = 0;
            self.moments.retain(|_| {
                i += 1;
                i % 2 == 1
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stage::Camera;
    use sunrise_sim::Params;

    fn start() -> (Stage, Inputs, Timeline) {
        let inputs = Inputs {
            controls: Controls {
                wind_speed_m_s: 1.0,
                wind_heading_rad: 0.0,
                sunlight_w_m2: 1000.0,
                auto_release: true,
            },
            wind_from_deg: 270.0,
        };
        let stage = Stage::new(
            Params::assumed_launch(),
            &inputs.controls,
            Camera::default(),
        );
        let timeline = Timeline::new(&stage, inputs);
        (stage, inputs, timeline)
    }

    fn play(steps: u64, stage: &mut Stage, inputs: &mut Inputs, timeline: &mut Timeline) {
        for _ in 0..steps {
            timeline.step(stage, inputs);
        }
    }

    #[test]
    fn plays_again_exactly_as_before() {
        let (mut stage, mut inputs, mut timeline) = start();
        play(400, &mut stage, &mut inputs, &mut timeline);
        inputs.controls.wind_speed_m_s = 3.0;
        timeline.change(inputs, false);
        play(100, &mut stage, &mut inputs, &mut timeline);
        let before = stage.world.film_points().to_vec();

        timeline.go_to(310, &mut stage, &mut inputs);
        assert_eq!((timeline.now(), timeline.end()), (300, 500));
        assert_eq!(inputs.controls.wind_speed_m_s, 1.0);
        play(200, &mut stage, &mut inputs, &mut timeline);
        assert_eq!(inputs.controls.wind_speed_m_s, 3.0);
        assert!(stage.world.film_points() == before);
    }

    #[test]
    fn a_change_after_going_back_makes_a_new_future() {
        let (mut stage, mut inputs, mut timeline) = start();
        play(650, &mut stage, &mut inputs, &mut timeline);
        let before = stage.world.film_points().to_vec();
        timeline.go_to(0, &mut stage, &mut inputs);
        // Where it was left can be reached again.
        timeline.go_to(650, &mut stage, &mut inputs);
        assert!(stage.world.film_points() == before);

        timeline.go_to(300, &mut stage, &mut inputs);
        inputs.controls.wind_speed_m_s = 5.0;
        timeline.change(inputs, false);
        assert_eq!((timeline.now(), timeline.end()), (300, 300));
        play(350, &mut stage, &mut inputs, &mut timeline);
        assert_eq!(inputs.controls.wind_speed_m_s, 5.0);
        assert!(stage.world.film_points() != before);
    }

    #[test]
    fn a_long_launch_does_not_fill_the_memory() {
        let (stage, _, mut timeline) = start();
        for step in 1..=1000 {
            timeline.now = step * APART;
            if timeline.now.is_multiple_of(timeline.apart) {
                timeline.keep(&stage);
            }
        }
        assert!(timeline.moments.len() <= MOST);
        assert!(timeline.moments.iter().all(|m| m.0 % timeline.apart == 0));
    }
}
