# sunrise

**Launch a balloon with sunlight.** Version 0.10.0

![A big grey balloon lifts a small blue box off a soccer field, with a person in a straw hat beside it](web/images/preview.jpg)

A solar balloon is a big, light, dark bag of air. The sun warms the air inside until the whole thing floats away. sunrise simulates the launch in real time: a fan blows air in through a hoop, the film fills and warms, the balloon pulls on a cord in someone's hands, and it lifts off with its box of instruments. You can change the sunlight and the wind while it runs, choose where to walk with the balloon and when to launch, go back to any earlier moment, see where the balloon is expected to go, and change the size and weight of the balloon before it starts.

**[Open it in your browser](https://sunrise.lumarestic.com/app/)** · **[See how a launch goes](https://sunrise.lumarestic.com)**

**Use it to learn, not to plan a flight.** The size, the weights, the hoop and how full the balloon is come from balloons that schools have really launched. Their builder runs the fan for about five minutes, and launches after another five. In calm weather and full sun, so does the simulator. How fast the fan fills it was chosen to fit. The field is 1,600 m above sea level, where the air is thinner. The trees and the power line are as tall as those around one of their fields, but where they stand is made up. The predicted path is a quick estimate, and can be tens of metres off before the launch. The simulator leaves out gusts and humidity, and it stops 80 m up. See [how far to trust it](NOTES.md#accuracy).

## Run it on your computer

It has only been tested on Ubuntu. You need [Rust](https://rustup.rs), and the usual tools for building programs:

```bash
sudo apt install git build-essential
```

Get the code:

```bash
git clone https://github.com/ejgottl/sunrise.git
```

Everything below is run from its folder:

```bash
cd sunrise
```

Start it:

```bash
cargo run --release -p sunrise-app
```

It can start with other settings, for example 3 m/s of wind and a 4 kg box:

```bash
cargo run --release -p sunrise-app -- --wind 3 --payload 4
```

To keep it, with an entry and an icon in your applications menu, run this. It is made for Linux desktops, on Wayland or X11, and installs only for you, without `sudo`:

```bash
scripts/install_linux.sh
```

With `--uninstall` it removes everything again. Once installed, `~/.local/bin/sunrise --help` lists the options.

Run through `cargo`, this program and the two tools below list all their options with `-- --help`.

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
| `packaging` | The entry for the applications menu. Its icon is `web/icon.svg`. |
| `scripts` | Building, installing, checking and publishing. |
| [NOTES.md](NOTES.md) | How the model works, what is assumed, and ideas for later. |
| [PUBLISHING.md](PUBLISHING.md) | How the site gets online. |

Building the site also needs `python3`, 3.11 or newer, the WebAssembly target and a matching `wasm-bindgen`:

```bash
rustup target add wasm32-unknown-unknown
```

```bash
cargo install wasm-bindgen-cli --version 0.2.130 --locked
```

Build it into `dist/`:

```bash
scripts/build-web.sh
```

Look at it on your computer, at <http://127.0.0.1:8417>. Stop it with Ctrl+C:

```bash
scripts/serve.py
```

Run every check, and build the site:

```bash
scripts/check-all.sh
```

### What gets built, and what to copy

| What | Where it ends up | To use it elsewhere |
|---|---|---|
| Desktop app | `target/release/sunrise`, after `cargo build --release -p sunrise-app` | Copy this one file. It needs no others, but it only runs on the kind of system it was built on, and not on a much older one. |
| Its menu entry and icon | `packaging/sunrise.desktop` and `web/icon.svg` | `scripts/install_linux.sh --help` shows where they go. The icon has to be called `sunrise.svg` there. In the entry, put the whole path of the program after `Exec=`. |
| Simulator as a web page | `dist/app/index.html` | Copy this one file, and double-click it to start. It works offline, and on any web server. |
| Whole site, with the landing page | `dist/` | Copy everything in it to the top folder of a web server. The landing page doesn't work by double-clicking. `_headers` is only for Cloudflare. |

To give the simulator to others, the web page is the better choice: it includes the license notices of the packages inside it. The desktop app doesn't.

## Who made it

sunrise is made by [Eric Gottlieb](https://github.com/ejgottl). Anthropic's Claude wrote the code and documentation, under Eric's direction.

The heating follows [EarthSHAB](https://github.com/tkschuler/EarthSHAB), a model for planning solar balloon flights. This product includes software written and developed by Code 5514 of the Naval Research Laboratory (NRL), and the University of Arizona. They do not endorse sunrise. ([EarthSHAB's license](web/licenses/EarthSHAB.txt))

The cloth is solved with the small-step method of Macklin and others (2019). The window and controls use [egui](https://github.com/emilk/egui).

## License

[MIT](LICENSE-MIT) or [Apache 2.0](LICENSE-APACHE), whichever you prefer. Anything you contribute is licensed the same way, unless you say otherwise.

The packages inside the web simulator have [their own licenses](https://sunrise.lumarestic.com/licenses.txt), which all fit these. The build checks that. If you share a built copy of the desktop program, include the notices of its packages too.
