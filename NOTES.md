# sunrise

A real-time simulator of a solar balloon launch, made with someone who
builds solar balloons with schools, called "the builder" below.

Started 2026-12-31. These notes come from a voice conversation, so correct
anything that was misheard.

## What it should show

Only the launch, not the flight afterwards:

1. Air is put into the balloon, with a fan or by the wind.
2. Sunlight heats the air inside.
3. The air expands and the balloon fills out.
4. The balloon lifts off, carrying its box.

The setting is a soccer field with trees and light poles around it and a power line further away. Each of
them can be turned off.

## Controls

- Wind speed
- Wind direction
- Amount of sunlight falling on the balloon
- Where Ray walks with the balloon: a click on the grass, or the arrow keys
- When to launch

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
  The simulator has no gusts, and they are not wanted yet.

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

Answers after seeing version 0.3.0, which looked "much more believable":

- The 15 minutes start when the fan is switched on. It runs for 5 minutes, and "it lifts after
  another 5 min".
- One layer of film passes an estimated 30 % of the light.
- It is let go when it pulls with the payload plus 300 g.
- The cord is 120 % of the length from the hoop to the payload, doubled over.
- How far it is walked upwind depends on the wind. Up to a light jog is possible, and it is "not
  feasible at higher wind speeds".
- The headset for a VR view would be a Quest 3S.

Answers after version 0.4.1:

- The film weighs 7.2 to 7.6 g/m², which is about 0.8 kg for the whole balloon.
- The balloon is walked upwind as soon as the envelope pulls itself up, by someone who walks backwards,
  facing it. The box is carried by them or by a second person.
- Once there is enough lift, they walk, jog or run with the wind. That takes the wind off the balloon,
  which climbs and straightens overhead.
- Then they give slack on the launch line, to see whether the balloon pulls the payload up. With two
  people, the one with the box lets go first.
- The launch line is 150 % of the length from hoop to payload.
- Launches are on fields about 1,600 m up, in slightly more than 1000 W/m² of sun.
- Wanted: a soccer field with trees 20 to 30 feet tall round it and a power line up to 200 m away and
  75 to 100 feet up; choosing where to walk and when to launch; and the predicted path, all the way
  until it clears the obstacles or hits one, changing with the wind and lift.
- The five gores are cut from 30 x 12 ft sheets, along a sine wave. That gives
  106 m² of film, as on a sphere 5.8 m across.

Answers after version 0.5.0:

- The purpose is for teachers and students to get to know how a launch looks, and how wind and sun
  decide whether it works.
- The places of the light poles and the power line are good, but they should be optional. No goals.
- Open space wanted downwind: about a soccer field.
- When the balloon heads for something while it is still held, they stop.
- The whole envelope, with charcoal, tape and hoop, weighs about 1.8 to 2 kg.

Answers after version 0.8.0:

- That weight was measured on a scale. It varies a bit, but stays in that range for the 5.8 m balloon.
- The balloon is about 75 % full when the fan is switched off.

Seen in the builder's launch photos and in a 360° video of a launch:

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

The simulated balloon climbs at 0.7 m/s after half a minute and 0.8 m/s at 80 m in calm air. Drag
sets this: 200 g of spare lift gives about 0.5 m/s, and 1 m/s takes about 700 g. The builder
lets go at 300 g, and so does this. It gains a little more as it warms further.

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

Accepted on 2026-12-31:

- `eframe` 0.38 (window, controls, web build), drawing with its `wgpu` renderer.
- `glam` 0.34 for vector maths.
- `wasm-bindgen`, pinned to 0.2.130 to match the installed command.

Skipped: `bevy` (large for one scene), `trunk` (a short build script does it), a
physics engine (the cloth and air model are custom anyway).

`scripts/licenses.py` checks every package's license and gathers the notices. `cargo-deny` is
the usual tool for the check, but the script was needed for the notices anyway.

Accepted for the command line: [clap](https://github.com/clap-rs/clap), for named options and `--help`, in the
window program and in the tools in `examples`. It is not in the web page.

Accepted for publishing: Wrangler 4.176.2, run through `npx`, as in florule.

## Known issues

Both are small, and were left as they are in 0.10.0.

- With a very light box, about 200 g, Ray can launch straight from the tarp, while the predicted path starts
  after the usual walk upwind. Such a balloon has enough lift for the launch about as soon as it can be
  walked. In `world.rs`, `tend` decides about the walk and `advance_phase` about the launch.
- `launch_log`, one of the two developer tools, doesn't check its options against the limits the window has,
  as `sunrise` and `snapshot` do.

## Ideas for later

- Ready-made launches for teachers. Each sets everything, asks the class for a guess, plays out, and then
  explains what happened. Six were planned: a good morning, a cloudy day, too much wind, a heavy box, a
  poor starting place, and the same place saved by choosing better. The predicted path stays hidden until
  the class has guessed. The filling and warming run at 8x and the launch at 1x. Each gets a link of its
  own, such as `/app/#too-windy`. A test should check that each launch still ends as its text says, in a
  job of its own, because the main check already takes long. Still to ask the builder: how old the
  students are, how long a lesson is, and which mistakes beginners really make.
- Ask the builder how much of the envelope's weight is charcoal. It hardly matters: the total is measured, and
  the split only changes how much heat the film holds, which is a few percent of what the air inside holds.
- Install scripts for other systems, next to `scripts/install-linux.sh`, such as macOS or Windows. The license
  notices of the packages in the desktop app have to go with it before it is offered as a download.
- `wasm-opt`, if the 4.2 MB web page is too big.
- `wasm-bindgen-futures`, to replace about 30 lines in
  `crates/sunrise-app/src/web.rs`. Already in the build through `eframe`.
- Gusts, with Ray running along. Not wanted for now.
- A VR view of the field through WebXR, which the builder asked about. It has to be drawn once per
  eye, fast enough for a headset, and the controls need a version that works there. For a
  Quest 3S, whose browser has WebXR.
- Watching one launch together on several screens. Sending the settings and the changes to the
  controls is enough, since the same ones give the same launch. Needs a small server.
- Break the line to the box when it is pulled too hard.
- A control for the height of the field. It is fixed at 1,600 m, where the air is thinner and lifts
  about 17 % less than at sea level.
- The end of the flight, when the balloon is cut down. As the builder describes it, the main line between
  the parachute and the envelope lets go. A second line, fixed to the very top of the envelope, then
  catches it, so that it turns upside down and the air drains out. That line runs down inside the
  envelope to the hoop, so that the envelope still comes down with the rest if its top rips off.
  In the builder's video it goes from round to a crumpled bag in about five seconds. It needs a
  scene of its own that starts high up, since the launch ends at 80 m. After the field.
- A second person, who carries the box.
- Match the sun's height to the date and place of a launch.
- More light from the sky under clouds, which scatter more than clear air does.
- More drag while climbing, as in EarthSHAB, if more flight recordings support it.

## How the first version works

- The film is a cloth of 1,121 points that resists stretching but not folding.
- The air inside has one temperature, one mass and one volume. The film has its
  own temperature.
- A fan blows air in through the hoop, which is held up to it. The fan counts as a little
  extra pressure at the mouth, 1 Pa, and any wind into the mouth adds to it. Filling ends at
  75 %, or when the balloon pushes back as hard as the fan blows. Above 2 m/s of wind the fan stays
  off. Slack film lets air in through only 24 % of the hoop, which makes the fan take 5 minutes.
- The hoop is held up until the warm air can carry the film, with just enough fan or wind to make up
  for what gets out. Set down earlier, the film would sink and squeeze all the air out.
- The person in the picture is called Ray. He holds the balloon by a cord, and the box lies on the
  ground with its line slack.
- If the wind turns, Ray walks round the tarp with the hoop, cord and box, so that the balloon stays
  over it. He holds the cord short, 1.6 m, until the balloon lifts 1.4 times its own weight.
- Then he lets out the cord to 3 m. In up to 2.5 m/s of wind he also picks up the box and walks upwind,
  as far as the wind blows in 10 s, as long as the film hangs well clear of the grass. In strong wind it
  may never do so, and then the launch is from the tarp.
- Once the balloon can lift 300 g more than everything weighs, he takes the box and moves with the
  wind, at up to a jog of 2.5 m/s. He goes as fast as the balloon does, and half a metre per second faster for
  each metre it is ahead of him, until it is nearly overhead: less than 27° from upright. In 2 m/s of wind it
  hangs 66° from upright before. Then he lets the cord out until the balloon pulls on the box
  with more than its weight, and lets go of both. Holding on a second longer would stop the balloon,
  which has 200 kg of air to move, and then it bounces and drops the box.
- In more than about 3 m/s he cannot keep up, and the box drags over the grass.
- "Launch now" starts the same walk at any time there is enough lift. "Let go now" drops everything at
  once. In the model the cord stops pulling as soon as it is let go.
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
- Ray steps back from film lower than 2 m, and holds the cord meanwhile. Ray walks along under the
  rising balloon until the cord has run out. Ray's body takes no part in the physics, which only knows
  where the cord is held. After the launch the cord pulls on nothing.
- The timeline keeps a copy of everything each 5 s, and the changes to the controls. Going back
  takes the nearest copy, and the same steps then give the same launch. Changing something after
  going back forgets what came later.
- The hoop is a rigid ring with its own weight. Three cords join it to the line.
- Heat formulas come from EarthSHAB, the solar balloon model the builder uses
  (<https://github.com/tkschuler/EarthSHAB>). One difference: cooling by wind
  uses Whitaker's sphere formula, well past the wind speeds it was published for.
- The sunlight control sets the direct sun. Light scattered by a clear sky and reflected
  by the grass follows from it, with EarthSHAB's formulas, and heats the film about half
  as much again. An empty balloon lying on the grass gets no light from below.
- The 175 kg or so of air in and around the balloon is what makes it move slowly.
  It is included as inertia.
- Wind is steady and slower near the ground.
- Trees, light poles and the power line are rods with round ends, in `field.rs`. The launch ends
  as soon as the film, the line or the box comes within 0.3 m of one. The launch cord can touch them.
  They do not change the wind, and their shade does not cool the balloon.
- Asked to go somewhere, Ray sets out once the balloon carries itself and its film is 1.7 m off the
  grass, and takes the box along. The pace leaves at most 0.25 m/s more wind on the balloon than
  there is, or 0.6 m/s in all, and is never above 1 m/s. So it is slow against the wind and quick with
  it. With the wind the balloon rises as they go, so 0.5 m is enough to set out. The launch waits until Ray is there.
- In 2 m/s the film is too low for that until the balloon pulls with about 4.4 kg, some 8:30 minutes after
  the start, and in 2.2 m/s until 12:00. In 2.4 m/s it takes 15 minutes, and in 3 m/s the film is only 0.6 m
  up by then. That fits the builder's "not feasible at higher wind speeds". Until 0.7.0 Ray could
  always go with the wind, and then dragged the film over the grass from 3 m/s on.
- At the launch Ray runs with the wind, wherever the last request was. Asked again during
  the run, Ray goes that way instead, at 1.3 to 2.5 m/s.
- Ray can be sent anywhere on the field.
- The tarp lies at the upwind end of the field, for the wind there is at the start, or in the middle if
  that is turned off. That leaves 90 m or more up to the trees in a wind along the field, and 60 m across it.
- Ray stops when the balloon, still held, would otherwise come within a metre of something. It is taken
  to hang downwind of where Ray would come to a stop, level with the hand in 2 m/s or more, and to swing on
  from there: 4 m after a walk at 0.6 m/s without wind. Ray then holds on, and launches again only after being
  sent somewhere else, or once the wind is changed. From the edge of the field Ray doesn't let the cord out
  towards something either. "Let go now" always works.
- When the wind turns, Ray goes round the tarp with it, and comes closer to the tarp where the field ends.
- Ray stays on the field, and lets the cord out on reaching its edge.
- The predicted path comes from a much simpler model in `forecast.rs`: one heavy lump of air with the
  drag of a sphere, and a box on a line below it. Ray walks by the same rules in both. It takes about
  0.2 ms, so it is worked out again five times a second. It starts from where everything is now. Before
  the launch, it is for the launch that starts once there is enough lift.

Left out: turbulence, warm and cold air mixing inside or passing each other in a tilted mouth,
extra scattered light under clouds, the balloon's shadow on
the grass below it, humidity, film touching
itself, and changes with altitude. The launch ends at 80 m.

## Accuracy

Doubling the motion steps changes the height after release by 0.1 %, and the climb speed by less.

In eleven launches, 4 and 5.8 m across and in winds of 0 to 5 m/s, the film stretched by at most
6 % while the hoop was picked up, and 3 % after that.

The predicted path was compared with full launches, by how far from the middle of the field the box is
when it is 9 m and 30 m up. Distances are in metres, downwind:

| Wind | Really | Predicted while standing | Predicted when let go |
|---|---|---|---|
| 1 m/s | 2, 36 | 2, 34 | 1, 32 |
| 2 m/s | 41, 119 | 36, 115 | 38, 113 |
| 3 m/s | 76, 204 | 99, 236 | 67, 189 |
| 4 m/s | 151, 326 | 148, 340 | 135, 303 |

Until 0.8.0 Ray went as fast as the wind, and so ran ahead of the balloon. With the heavier envelope it then
bounced on the cord in 2 m/s, and the box went 82 m before it was 9 m up. Ray now follows the balloon.
The path turns orange when it passes anything by less than 8 m.

Where the launch starts decides a lot. Full launches in full sun, with the wind from the west:

| Wind | From the upwind end | From the middle |
|---|---|---|
| 0.5 m/s | clear, lifts off after 9:45 | |
| 1 m/s | clear, lifts off after 9:25 | |
| 2 m/s | clear, lifts off after 8:15 | clear by 7 m |
| 2 m/s, first walked to 40 m west of the middle | | clear by 29 m, lifts off after 11:39 |
| 2.5 m/s | | clear by 3 m |
| 3 m/s | clear by 6 m | caught in the trees |
| 4 and 5 m/s | caught in the trees | |

Across the field there is less room: a 2 m/s wind from the south clears the trees by 9 m, and in 3 m/s the balloon
is caught.

The time until lift-off was compared with what the builder said, about 15 minutes with sunny skies
and no wind, and not standing up under heavy cloud:

| Direct sunlight, no wind | Lift-off | |
|---|---|---|
| 1000 W/m² | 9:45 | filled after 5:04 |
| 900 W/m² | 11:08 | |
| 800 W/m² | 13:28 | |
| 700 W/m² | not within 15 minutes | carries itself after 5:22 |
| 400 W/m² | no | after 9:13 |
| 300 W/m² | no | after 15:50 |
| 200 W/m² | no | not within 15 minutes |
| 150 W/m² | no | not within 20 minutes |

The builder's later answer, 5 minutes of fan and "it lifts after another 5 min", fits better still. The weight
was measured, and the 75 % it is filled to and the 30 % of light that passes the film are the
builder's figures. Only the 24 % of the hoop that lets air in was chosen to fit, to make the fan take
5 minutes. That it lifts off less than 5 minutes later was not fitted.

From 0.4.1 to 0.8.0 the envelope weighed about 1 kg, counting the film without its charcoal, and was filled to 60 %.
That launched at almost the same time, because the two mistakes cancelled out.

Version 0.3.0 had a fault: at 2.5 m/s of wind the balloon emptied, and the simulator stopped. Laid
flat, the hoop could turn over as it was let go, and then the wind no longer held the air in. The hoop
is no longer laid flat, and an emptied balloon no longer stops anything.

A review of 0.4.0 found more, fixed in 0.4.1: a 1.5 m balloon could still empty and stop the simulator,
if the wind turned round in the first second; a turn of the wind ended the filling early; and the
line to the box was pulled tight before the launch, though it is made to break easily. The box now
waits closer to Ray.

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
- **Wind on the ground.** EarthSHAB has none. In sunrise, a 5 m/s wind slows the warming, but
  fills the balloon in half the time, so lift-off comes a minute sooner than at 1 m/s.

## Assumed values

All in `Params::assumed_launch()` in `crates/sunrise-sim/src/params.rs`.

| What | Value | From |
|---|---|---|
| Diameter | 5.8 m | The builder |
| Payload with box | 2 kg | The builder |
| Hoop | 1.22 m across, 50 g | The builder. Both scale with the balloon |
| Lets go at | 300 g of spare lift | The builder |
| Launch cord | 1.6 m over the tarp, 3 m while it waits, 9 m on each side at most | Guess. The last from the builder: 150 % of hoop to payload |
| Moves with the wind at the launch | At up to 2.5 m/s | Guess. The builder: "walking, jogging or running" |
| Walks the balloon upwind | As far as the wind blows in 10 s, in up to 2.5 m/s | Guess. The builder: it "depends on the wind speed" |
| Hoop open to the fan | 24 % | Chosen so that the fan takes 5 minutes |
| Film with charcoal | 16.8 g/m² | Makes the whole envelope 1.9 kg. The builder weighed theirs: 1.8 to 2 kg. The bare film is 7.2 to 7.6 |
| Tape | 2.4 g per metre of seam | Guess: common package tape |
| Cord down to the box | 6 m | The video |
| Light passing one layer of film | 30 % | The builder's estimate |
| Light bouncing off it | 10 % | Guess |
| Grass reflects | 20 % of sunlight | EarthSHAB |
| Fan | 1 Pa over the hoop | Guess: a box fan moving about 0.5 m³/s |
| Filled to | 75 % | The builder |
| Air outside | 15 °C, 835 hPa | Guess. The pressure is normal at 1,600 m, about as high as the builder's fields |
| Sun | 45° high, south-southeast | Guess |

The field is in `crates/sunrise-sim/src/field.rs`:

| What | Value | From |
|---|---|---|
| Soccer field | 100 x 64 m, from west to east | Guess: a common size |
| Trees | 6 to 9 m tall, about 10 m outside the lines | The builder: 20 to 30 feet, around the edge. The distance is a guess |
| Power line | 30 m tall, 200 m to the east | The builder: 75 to 100 feet, up to 200 m away. The side is a guess |
| Light poles | Four, 18 m tall, beside the long sides | Guess. The builder mentioned light poles |

With these, 1000 W/m² of sun and a 1 m/s wind, it lifts off after 9:25,
with the air inside 17 °C warmer than outside.
