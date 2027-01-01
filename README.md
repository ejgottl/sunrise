# sunrise

**Launch a balloon with sunlight.** Version 0.9.0

![A big grey balloon lifts a small blue box off a soccer field, with a person in a straw hat beside it](web/images/preview.jpg)

A solar balloon is a big, light, dark bag of air. The sun warms the air inside until the whole thing floats away. sunrise simulates the launch in real time: a fan blows air in through a hoop, the film fills and warms, the balloon pulls on a cord in someone's hands, and it lifts off with its box of instruments. You can change the sunlight and the wind while it runs, choose where to walk with the balloon and when to launch, go back to any earlier moment, see where the balloon is expected to go, and change the size and weight of the balloon before it starts.

**[Open it in your browser](https://sunrise.lumarestic.com/app/)** · **[See how a launch goes](https://sunrise.lumarestic.com)**

**Use it to learn, not to plan a flight.** The size, the weights, the hoop and how full the balloon is come from balloons that schools have really launched. Their builder runs the fan for about five minutes, and launches after another five. In calm weather and full sun, so does the simulator. How fast the fan fills it was chosen to fit. The field is 1,600 m above sea level, where the air is thinner. The trees and the power line are as tall as those around one of their fields, but where they stand is made up. The predicted path is a quick estimate, and can be tens of metres off before the launch. The simulator leaves out gusts and humidity, and it stops 80 m up. See [how far to trust it](NOTES.md#accuracy).

## Run it on your computer

You need [Rust](https://rustup.rs). It has only been tested on Ubuntu.

```bash
cargo run --release -p sunrise-app
```

It can start with other settings, for example 3 m/s of wind and a 4 kg box:

```bash
cargo run --release -p sunrise-app -- --wind 3 --payload 4
```

This program and the two tools below list all their options with `-- --help`.

Save pictures of a launch, at 60 and 566 seconds in a 1 m/s wind:

```bash
cargo run --release -p sunrise-app --example snapshot -- --wind 1 --times 60 566
```

Print a launch as a table instead (wind in m/s, sunlight in W/m², diameter in m, payload in kg):

```bash
cargo run --release -p sunrise-sim --example launch_log -- --wind 1 --sunlight 1000 --diameter 5.8 --payload 2
```

## Work on it

| Where | What |
|---|---|
| `crates/sunrise-sim` | The physics, without graphics. Every number that affects a launch is in `src/params.rs`. |
| `crates/sunrise-app` | The 3D view and controls, for the window and the web. |
| `web` | The landing page, the page around the simulator, and license texts that some packages leave out. |
| `scripts` | Building, checking and publishing. |
| [NOTES.md](NOTES.md) | How the model works, what is assumed, and open questions. |
| [PUBLISHING.md](PUBLISHING.md) | How the site gets online. |

Building the site also needs `python3`, the WebAssembly target and a matching `wasm-bindgen`:

```bash
rustup target add wasm32-unknown-unknown
```

```bash
cargo install wasm-bindgen-cli --version 0.2.130 --locked
```

Build it into `dist/`. The file `dist/app/index.html` is the whole simulator, and also works when you open it by double-clicking:

```bash
scripts/build-web.sh
```

Run every check, and build the site:

```bash
scripts/check-all.sh
```

## Who made it

sunrise is made by [Eric Gottlieb](https://github.com/ejgottl). Anthropic's Claude wrote the code and documentation, under Eric's direction.

The heating follows [EarthSHAB](https://github.com/tkschuler/EarthSHAB), a model for planning solar balloon flights. This product includes software written and developed by Code 5514 of the Naval Research Laboratory (NRL), and the University of Arizona. They do not endorse sunrise. ([EarthSHAB's license](web/licenses/EarthSHAB.txt))

The cloth is solved with the small-step method of Macklin and others (2019). The window and controls use [egui](https://github.com/emilk/egui).

## License

[MIT](LICENSE-MIT) or [Apache 2.0](LICENSE-APACHE), whichever you prefer. Anything you contribute is licensed the same way, unless you say otherwise.

The packages inside the web simulator have [their own licenses](https://sunrise.lumarestic.com/licenses.txt), which all fit these. The build checks that. If you share a built copy of the desktop program, include the notices of its packages too.
