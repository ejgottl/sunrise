# sunrise

**Launch a balloon with sunlight.**

![A big grey balloon lifts a small blue box off a grassy field, with a person in a straw hat beside it](web/images/preview.jpg)

A solar balloon is a big, light, dark bag of air. The sun warms the air inside until the whole thing floats away. sunrise simulates the launch in real time: air is scooped in through a hoop, the film fills and warms, the balloon pulls on its cord, and it lifts off with its box of instruments. You can change the sunlight and the wind while it runs, and the size and weight of the balloon before it starts.

**[Open it in your browser](https://sunrise.lumarestic.com/app/)** · **[See how a launch goes](https://sunrise.lumarestic.com)**

It is made for learning, not for planning a flight. See [how far to trust it](NOTES.md#accuracy).

## Run it on your computer

You need [Rust](https://rustup.rs). It has only been tested on Ubuntu.

```bash
cargo run --release -p sunrise-app
```

Print a launch as a table instead (wind in m/s, sunlight in W/m², diameter in m, payload in kg):

```bash
cargo run --release -p sunrise-sim --example launch_log -- 1 1000 5.8 2
```

## Work on it

| Where | What |
|---|---|
| `crates/sunrise-sim` | The physics, without graphics. Every number that affects a launch is in `src/params.rs`. |
| `crates/sunrise-app` | The 3D view and controls, for the window and the web. |
| `web` | The landing page, and the page around the simulator. |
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

## Credits

The heating follows [EarthSHAB](https://github.com/tkschuler/EarthSHAB), a model for planning solar balloon flights.

## License

[MIT](LICENSE-MIT) or [Apache 2.0](LICENSE-APACHE), whichever you prefer.
