# sunrise

A real-time simulator of a solar balloon launch, for a friend of Eric's who
builds solar balloons with schools.

Started 2026-12-31. These notes come from a voice conversation, so correct
anything that was misheard.

## What it should show

Only the launch, not the flight afterwards:

1. Air is put into the balloon, with a fan or by the wind.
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
- About 2 kg of envelope, including the hoop at the mouth, and about 2 kg of
  payload. The bare film comes to only about 0.8 kg.

Added by the builder later the same day, after seeing the simulator:

- The hoop is a carbon fibre rod, 48 inches across, about 50 g.
- 2 inch package tape on the 5 seams.
- It is filled with a box fan, or by some wind, on a 30 x 30 ft tarp.
- From inflation to launch takes about 15 minutes with sunny skies and no wind.
- In very cloudy weather it does not warm up enough to stand. "It's like right on the edge."
- The simulated film looked a little too dark. The real film is slightly see-through.
- The balloon is not held down. It lifts and pulls on a paracord launch line, and is let go
  when it pulls with the weight of the payload plus "a couple hundred grams more".
- Gusts can blow it back down meanwhile, so the person often has to run along with it.
  The simulator has no gusts, and Eric does not want them yet.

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

The simulated balloon gets going more slowly: about 0.3 m/s after 20 s, 0.6 m/s
after a minute, and 0.9 m/s at 80 m. With 200 g of spare lift, as the builder describes, 175 kg of air and
balloon cannot speed up faster than that. So the real one had more lift when it left, or was
already rising on its line.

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

`scripts/licenses.py` checks every package's license and gathers the notices. `cargo-deny` is
the usual tool for the check, but the script was needed for the notices anyway.

Accepted for publishing: Wrangler 4.176.2, run through `npx`, as in florule.

## Ideas for later

- `wasm-opt`, if the 3.9 MB web page is too big.
- `wasm-bindgen-futures`, to replace about 30 lines in
  `crates/sunrise-app/src/web.rs`. Already in the build through `eframe`.
- Start less full, once the builder says how full it is.
- Lower air pressure for high places. Air at 1,600 m is about 17 % thinner, which
  means 17 % less lift.
- Match the sun's height to the date and place of a launch.
- More light from the sky under clouds, which scatter more than clear air does.
- More drag while climbing, as in EarthSHAB, if more flight recordings support it.

## How the first version works

- The film is a cloth of 1,121 points that resists stretching but not folding.
- The air inside has one temperature, one mass and one volume. The film has its
  own temperature.
- A fan blows air in through the hoop, which is held up to it. The fan counts as a little
  extra pressure at the mouth, 1 Pa, and any wind into the mouth adds to it. Filling ends at
  90 %, or when the balloon pushes back as hard as the fan blows. The hoop is then set down.
  The box stays put until the balloon could lift 200 g more. "Let go now" overrides that.
- Film lets part of the light through. What passes the near side can still warm the far side.
  The same number sets how see-through it looks.
- The tape's weight is on the five seams, and the rest of the envelope's is spread evenly.
- The tarp is only for show. A white one would reflect more light than grass does.
- The mouth stays open. The pressure there is the same inside and outside, so warm
  air pushes the film out above the mouth and lets it sag below. Air passes through
  the hoop as through any sharp-edged opening, driven by the pressure left over and
  by wind blowing in. The air that comes in is mixed with the rest at once.
- The hoop is a rigid ring with its own weight. Three cords join it to the line.
- Heat formulas come from EarthSHAB, the solar balloon model Eric's friend uses
  (<https://github.com/tkschuler/EarthSHAB>). One difference: cooling by wind
  uses Whitaker's sphere formula, well past the wind speeds it was published for.
- The sunlight control sets the direct sun. Light scattered by a clear sky and reflected
  by the grass follows from it, with EarthSHAB's formulas, and heats the film about half
  as much again. An empty balloon lying on the grass gets no light from below.
- The 175 kg or so of air in and around the balloon is what makes it move slowly.
  It is included as inertia.
- Wind is steady and slower near the ground.

Left out: turbulence, warm and cold air passing each other in a tilted mouth, cooler
air collecting at the bottom, extra scattered light under clouds, the balloon's shadow on
the grass below it, humidity, film touching
itself, and changes with altitude. The launch ends at 80 m.

## Accuracy

Doubling the motion steps changes the height after release by 2.3 % and the climb speed by
0.3 %.

In ten launches, 4 and 5.8 m across and in winds of 0 to 5 m/s, the film stretched by at most
6 % while the hoop was picked up, and 4 % after that.

The balloon picks up speed more slowly than the one in the video, see above. The time
until lift-off was compared with one thing the builder said, about 15 minutes with sunny skies
and no wind:

| Direct sunlight, no wind | Lift-off | With film that passes 45 % instead of 55 % |
|---|---|---|
| 1000 W/m² | 8:52 | 6:17 |
| 800 W/m² | 12:52 | 8:15 |
| 300 W/m² | stays down, 4 °C warmer | |
| 200 W/m² | stays down, 2 °C warmer | |

Standing up takes about 5 °C. So it stands from roughly 350 W/m² of direct sun, a brighter sky
than the builder's "right on the edge" suggests, while the 15 minutes ask for film that absorbs
even less. 55 % is a compromise between the two. Part of the 15 minutes may be work that the
simulator leaves out.

## Compared with EarthSHAB

Done on 2026-12-31 with EarthSHAB's own code, commit `d3f32b3`, without its winds and
maps, and with sunrise as it was then: opaque film absorbing 93 % of the light, a 1 m hoop
of 0.4 kg, and filling by hand. sunrise's film has changed since, so its times are longer now.
Both had a 5.8 m balloon, 2 kg of envelope, 2.03 kg below it, 15 °C at sea level, no
wind, and the sun 45° up giving 877 W/m² of direct light (EarthSHAB's own value).

| | EarthSHAB | sunrise |
|---|---|---|
| Lift-off, each from its own start | 2:43, from full and cold | 5:12, including 3:40 of filling |
| Lift-off, both from the end of filling | 0:37 | 1:26 |
| Air warmer than outside when lift equals weight | 9.6 °C | 10.1 °C |
| Speed 80 m up | 0.80 m/s | 1.32 m/s |

Where the 0:49 between 0:37 and 1:26 comes from, changing one thing after another:

| Difference | Adds |
|---|---|
| Heat passes from film to air 15 % faster in EarthSHAB, and small differences in infrared | 0:04 |
| sunrise's balloon is open and soft: it draws in cold air, is only 97 % full, and casts a smaller shadow | 0:29 |
| sunrise waited for 5 % spare lift | 0:16 |

With those switched off, the two agree. The first comparison found that sunrise left out
light from the sky (108 W/m²) and the ground (124 W/m²). That had made it lift off at 9:03.
sunrise now has both.

- **Drag.** EarthSHAB multiplies drag by 4.5 while climbing (`Upsilon`). sunrise does not. In
  EarthSHAB's bundled SHAB14-V recording the balloon climbs at 1.5 to 1.8 m/s from 1.6 to
  6 km. With 4.5, EarthSHAB gives 1.0 to 1.85 m/s, and without it 1.8 to 3.8 m/s. One flight,
  and 4.5 may have been chosen to fit flights like it.
- **Film to air.** `get_q_int` in EarthSHAB multiplies by density squared and also divides by
  kinematic viscosity squared, which already contains density. The units do not work out. At
  sea level it adds about 15 %, but 18 km up it leaves only about a quarter of the heat flow.
  Possibly a mistake there. sunrise counts density once.
- **Wind on the ground.** EarthSHAB has none. In sunrise, raising it from 1 to 5 m/s
  delays lift-off by 40 s at the starting settings.

## Assumed values

All in `Params::assumed_launch()` in `crates/sunrise-sim/src/params.rs`.

| What | Value | From |
|---|---|---|
| Diameter | 5.8 m | The builder |
| Payload with box | 2 kg | The builder |
| Hoop | 1.22 m across, 50 g | The builder. Both scale with the balloon |
| Lets go at | 200 g of spare lift | The builder |
| Film | 17.7 g/m² | The builder's 2 kg without the hoop and tape, spread evenly |
| Tape | 2.4 g per metre of seam | Guess: common package tape |
| Cord down to the box | 6 m | The video |
| Light passing one layer of film | 55 % | Chosen to fit the 15 minutes and the cloudy day, see below |
| Light bouncing off it | 10 % | Guess |
| Grass reflects | 20 % of sunlight | EarthSHAB |
| Fan | 1 Pa over the hoop | Guess: a box fan moving about 0.5 m³/s |
| Filled to | 90 % | Guess |
| Air outside | 15 °C, at sea level | Guess |
| Sun | 45° high, south-southeast | Guess |

With these, 1000 W/m² of sun and a 1 m/s wind, it lifts off after 9:24,
with the air inside 11 °C warmer than outside.

## Open questions

- Do the 15 minutes start when the fan is switched on, or when the balloon is full? How much
  of it is the balloon warming, and how much is getting ready?
- How see-through is the film? Measuring the light behind one layer with a phone's light meter
  would settle the least certain number here.
