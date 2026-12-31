# sunrise

A real-time simulator of a solar balloon launch, for a friend of Eric's who
builds solar balloons with schools.

Started 2026-12-31. These notes come from a voice conversation, so correct
anything that was misheard.

## What it should show

Only the launch, not the flight afterwards:

1. Air is put into the balloon by hand.
2. Sunlight heats the air inside.
3. The air expands and the balloon fills out.
4. The balloon lifts off, carrying its box.

The setting is an open, grassy field.

## Controls

- Wind speed
- Wind direction
- Amount of sunlight falling on the balloon

## The real balloon

From the builder (2026-12-31):

- 5.8 m across (an earlier message said 20 ft), made of 5 gores cut from painter's
  plastic 30 ft long and 12 ft wide, 8 microns thick.
- About 2 kg of envelope, including the hula hoop at the mouth, and about 2 kg of
  payload. The bare film comes to only about 0.8 kg.

Seen in his launch photos and in a
[360° video of a launch](https://www.youtube.com/watch?v=yMwqHu4X98M):

- The film is clear, dusted with charcoal on a white tarp. It ends up grey and
  slightly see-through, with dark tape on the seams.
- **The mouth is never tied.** It stays open, held round by the hoop.
- Below it hang three cords, a small white tracker, an orange parachute, and a
  light blue cooler with the instruments. The 360° camera hangs beside the cooler.
- The film is still wrinkled at lift-off, so it is not full. The simulator starts
  at 90 %.
- It is launched from a field or a paved yard. Indoors the balloons are filled
  with a box fan.

Measured in the video. The camera's height comes from people on the grass, assumed
to be 1.6 m tall, so everything here could be 15 % off:

| What | Value |
|---|---|
| Widest part, from its shadow at four moments | 5.2 to 5.5 m |
| Widest part, from below | 5.9 m |
| Balloon's middle above the camera | 9 to 10 m |
| Climb over the first few seconds | 1.0 to 1.25 m/s |
| Sun above the horizon | 27° |

The simulator climbs at about 1 m/s.

## Decisions

- Written in Rust.
- Runs in a native window during development.
- The final product is a single static web page: WebAssembly with some HTML
  around it.
- The balloon envelope is a cloth simulation.
- Keep it simple: no turbulence.
- The balloon starts as the builder's real one: 5.8 m across, 2 kg of envelope and
  2 kg of payload. All three are adjustable.

## Goal

- Run in real time, including in the browser if possible.

## Tools

Accepted by Eric on 2026-12-31:

- `eframe` 0.38 (window, controls, web build), drawing with its `wgpu` renderer.
- `glam` 0.34 for vector maths.
- `wasm-bindgen`, pinned to 0.2.130 to match the installed command.

Skipped: `bevy` (large for one scene), `trunk` (a short build script does it), a
physics engine (the cloth and air model are custom anyway).

Accepted for publishing: Wrangler 4.176.2, run through `npx`, as in florule.

## Ideas for later

- `wasm-opt`, if the 3.9 MB web page is too big.
- `wasm-bindgen-futures`, to replace about 30 lines in
  `crates/sunrise-app/src/web.rs`. Already in the build through `eframe`.
- Start less full, once the builder says how full it is.
- Lower air pressure for high places. Air at 1,600 m is about 17 % thinner, which
  means 17 % less lift.
- Match the sun's height to the date and place of a launch.
- Compare launches with EarthSHAB, using the same settings in both.

## How the first version works

- The film is a cloth of 1,121 points that resists stretching but not folding.
- The air inside has one temperature, one mass and one volume. The film has its
  own temperature.
- Air is scooped in with the hoop in sweeps. On each swing back the hoop tips over,
  which folds the film shut behind it. The hoop is then set down on the grass, and
  the box is held down until there is 5 % more lift than weight. "Let go now"
  overrides that.
- The mouth stays open. The pressure there is the same inside and outside, so warm
  air pushes the film out above the mouth and lets it sag below. Air passes through
  the hoop as through any sharp-edged opening, driven by the pressure left over and
  by wind blowing in. The air that comes in is mixed with the rest at once.
- The hoop is a rigid ring with its own weight. Three cords join it to the line.
- Heat formulas come from EarthSHAB, the solar balloon model Eric's friend uses
  (<https://github.com/tkschuler/EarthSHAB>). One difference: cooling by wind
  uses Whitaker's sphere formula, well past the wind speeds it was published for.
- The 175 kg or so of air in and around the balloon is what makes it move slowly.
  It is included as inertia.
- Wind is steady and slower near the ground.

Left out: turbulence, warm and cold air passing each other in a tilted mouth, cooler
air collecting at the bottom, sunlight from the sky and grass, humidity, film touching
itself, and changes with altitude. The launch ends at 80 m.

## Accuracy

Doubling the motion steps changes the height and climb speed after release by less
than 1 %.

In ten launches, 1.5 to 8 m across and in winds of 1 to 8 m/s, the film stretched by at
most 6.5 % once the balloon stood on its own. While it is being filled, the swinging hoop
tugs harder for moments: up to 9 % at the starting settings, 19 % for the full-size ones in
strong wind, and 33 % for the smallest. That affects how it looks, not when it lifts off.

The balloon's climb is close to the one in the video. The time until lift-off has
not been compared with a real launch, or with EarthSHAB itself.

## Assumed values

All in `Params::assumed_launch()` in `crates/sunrise-sim/src/params.rs`.

| What | Value | From |
|---|---|---|
| Diameter | 5.8 m | The builder |
| Payload with box | 2 kg | The builder |
| Film | 15.1 g/m² | The builder's 2 kg without the hoop, spread evenly |
| Cord down to the box | 6 m | The video |
| Absorbs sunlight | 93 % | EarthSHAB |
| Hoop | 1 m across, 0.4 kg | Guess: a common hula hoop. Both scale with the balloon |
| Filled by hand to | 90 % | Guess |
| Air outside | 15 °C, at sea level | Guess |
| Sun | 45° high, south-southeast | Guess |

With these, 1000 W/m² of sun and a 1 m/s wind, it lifts off after almost eight
minutes, with the air inside 11 °C warmer than outside.

## Open questions

- How wide is the hoop, and what does it weigh?
- How is it filled outdoors, and how full is it at lift-off?
- How long does it take from filling to lift-off, and in what weather?
- Is it held down until release, or does it lift off on its own?
