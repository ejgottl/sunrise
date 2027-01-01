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

Added after seeing version 0.1.0 and sending a phone video of a launch:

- It flies without being completely full. A big lump of air sits at the top, and the sides near
  the bottom droop.
- Nobody pumps air in by hand, only the fan or the wind does.
- The person holds the balloon by a double loop of paracord through the joint where the hoop's
  lines meet, and never lets go of it during inflation. The line to the box is made to break at a
  low force, in case an aircraft hits it, so it must not hold the balloon. To launch, the person
  drops one end and the cord runs out.
- The climb is roughly 1 m/s.
- The fan stands at the mouth of the hoop. The balloon is lined up with the wind first, and the fan
  is moved if needed. Above 2 m/s of wind it needs no fan.
- The balloon is kept on the tarp only while it is filled. Once it stands, it is walked "to an
  appropriate distance upwind", and then walked along during the launch.

Seen in his launch photos and in a
[360° video of a launch](https://www.youtube.com/watch?v=yMwqHu4X98M):

- The film is clear, dusted with charcoal on a white tarp. It ends up grey and
  slightly see-through, with dark tape on the seams.
- **The mouth is never tied.** It stays open, held round by the hoop.
- Below it hang three cords, a small white tracker, an orange parachute, and a
  light blue cooler with the instruments. The 360° camera hangs beside the cooler.
- The film is still wrinkled at lift-off, so it is not full. Folds run down to the hoop.
- The box already hangs in the air while the person still holds both ends of the cord, which
  reaches from their hands to just below the hoop.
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

The simulated balloon climbs at 0.7 m/s after half a minute and 0.9 m/s at 80 m in calm air. Drag
sets this: 200 g of spare lift gives about 0.5 m/s, and 1 m/s takes about 700 g. The builder
lets go at "at least" 200 g, so it lets go at 400 g here. It gains the rest as it warms further.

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
- Gusts, with Ray running along. Not wanted for now.
- A VR view of the field through WebXR, which the builder asked about. It has to be drawn once per
  eye, fast enough for a headset, and the controls need a version that works there. Trigger: knowing
  which headset it is for.
- Watching one launch together on several screens. Sending the settings and the changes to the
  controls is enough, since the same ones give the same launch. Needs a small server.
- Break the line to the box when it is pulled too hard.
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
  60 %, or when the balloon pushes back as hard as the fan blows. The hoop is then set down.
  Above 2 m/s of wind the fan stays off.
- The person in the picture is called Ray. He holds the balloon by a cord, and the box lies on the
  ground with its line slack.
- If the wind turns, Ray walks round the tarp with the hoop, cord and box, so that the balloon stays
  over it. He holds the cord short, 1.6 m, until the balloon lifts 1.4 times its own weight.
- Then he lets out the cord to 3 m. In any wind he also picks up the box and walks 10 m upwind, as
  long as the film hangs well clear of the grass. In strong wind it may never do so, and then the
  launch is from the tarp. Once
  the balloon can lift 400 g more than everything weighs, the cord is let out, the box is picked
  up, and the cord runs out. In the model the cord stops pulling as soon as it is let out. "Let
  go now" does the same at any time.
- Film lets part of the light through. What passes the near side can still warm the far side.
  The same number sets how see-through it looks.
- The tape's weight is on the five seams, and the rest of the envelope's is spread evenly.
- The tarp is only for show. A white one would reflect more light than grass does.
- The mouth stays open. The pressure there is the same inside and outside, so warm
  air pushes the film out above the mouth and lets it sag below. Air passes through
  the hoop as through any sharp-edged opening, driven by the pressure left over and
  by wind blowing in. Air that
  comes in after filling stays below the warm air, at the outside temperature. It carries nothing
  and does not push on the film, so the warm air makes a lump and the film below hangs slack.
- Only film around warm air gives it heat.
- The folds are drawn by the shader. Their depth follows from how slack the cloth is, but they
  are not part of the cloth, whose points are too far apart.
- Ray steps back from film lower than 2 m, and holds the cord meanwhile. He walks along under the
  rising balloon until the cord has run out. His body takes no part in the physics, which only knows
  where the cord is held. After the launch the cord pulls on nothing.
- The timeline keeps a copy of everything each 5 s, and the changes to the controls. Going back
  takes the nearest copy, and the same steps then give the same launch. Changing something after
  going back forgets what came later.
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

Left out: turbulence, warm and cold air mixing inside or passing each other in a tilted mouth,
extra scattered light under clouds, the balloon's shadow on
the grass below it, humidity, film touching
itself, and changes with altitude. The launch ends at 80 m.

## Accuracy

Doubling the motion steps changes the height after release by 2.3 % and the climb speed by
0.3 %.

In twelve launches, 4 and 5.8 m across and in winds of 0 to 5 m/s, the film stretched by at most
6 % while the hoop was picked up, and 3 % after that.

The time until lift-off was compared with what the builder said, about 15 minutes with sunny skies
and no wind, and not standing up under heavy cloud:

| Direct sunlight, no wind | Lift-off | |
|---|---|---|
| 1000 W/m² | 12:04 | |
| 800 W/m² | not in 20 minutes | 17 °C warmer, 0.2 kg short |
| 400 W/m² | no | stands, 10 °C warmer |
| 300 W/m² | no | only just stands, 8 °C warmer |
| 200 W/m² | no | never stands, 5 °C warmer |

The 30 % of light that passes the film, and the 60 % it is filled to, were chosen to fit this. So
the agreement does not prove the model. At 60 % full, with 1000 W/m² and no wind, lift-off came
after 9:23 with 20 %, 10:26 with 25 % and 12:04 with 30 %, and not within 15 minutes with 38 %.
Filled to only 50 %, the balloon has to get about 22 °C warmer, and did not lift off within 13
minutes even with 20 %. Part of the 15 minutes may also be work that the simulator leaves out.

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
  delays lift-off by a minute at the starting settings.

## Assumed values

All in `Params::assumed_launch()` in `crates/sunrise-sim/src/params.rs`.

| What | Value | From |
|---|---|---|
| Diameter | 5.8 m | The builder |
| Payload with box | 2 kg | The builder |
| Hoop | 1.22 m across, 50 g | The builder. Both scale with the balloon |
| Lets go at | 400 g of spare lift | The builder: at least 200 g, and a climb of about 1 m/s |
| Launch cord | 1.6 m over the tarp, 3 m while it waits, a 6.5 m loop at most | Guess, and the video |
| Walks the balloon upwind | 10 m | Guess. The builder: "an appropriate distance" |
| Film | 17.7 g/m² | The builder's 2 kg without the hoop and tape, spread evenly |
| Tape | 2.4 g per metre of seam | Guess: common package tape |
| Cord down to the box | 6 m | The video |
| Light passing one layer of film | 30 % | Chosen to fit the 15 minutes and the cloudy day, see "Accuracy" |
| Light bouncing off it | 10 % | Guess |
| Grass reflects | 20 % of sunlight | EarthSHAB |
| Fan | 1 Pa over the hoop | Guess: a box fan moving about 0.5 m³/s |
| Filled to | 60 % | Chosen to fit as well. The builder: "without being completely spherically inflated" |
| Air outside | 15 °C, at sea level | Guess |
| Sun | 45° high, south-southeast | Guess |

With these, 1000 W/m² of sun and a 1 m/s wind, it lifts off after 13:11,
with the air inside 18 °C warmer than outside.

## Open questions

- Does the air really warm this fast? Here it is 10 °C warmer after three and a half minutes. Of
  version 0.2.0, which filled further, the builder said that the balloon looks fuller than its
  lift suggests, and that the air heats up pretty quickly.
- How full is the balloon when the fan is switched off?
- How far upwind is the balloon walked before the launch?
- Do the 15 minutes start when the fan is switched on, or when the balloon is full? How much
  of it is the balloon warming, and how much is getting ready?
- How see-through is the film? Measuring the light behind one layer with a phone's light meter
  would settle the least certain number here.
