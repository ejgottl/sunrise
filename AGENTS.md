# AGENTS.md — sunrise

A simulator of solar balloon launches, in Rust, for the desktop and the web. Read [NOTES.md](NOTES.md) before changing the model, and [PUBLISHING.md](PUBLISHING.md) before publishing.

## Structure

- `crates/sunrise-sim`: physics and flight simulation library (kept separate from UI).
- `crates/sunrise-app` and `web/`: desktop and web front ends.

## Licenses

sunrise is `MIT OR Apache-2.0`, and everything in it has to fit that.

- Ask before adding a dependency. `scripts/licenses.py` stops the build if a license does not fit. Do not add a license to its list to get past it: ask.
- Never copy code, pictures, fonts or data under the GPL, LGPL, AGPL, MPL or a non-commercial license, or with no license at all.
- When you borrow a formula, a constant or a method, name the source in a comment there. If its license asks for a notice, put the text in `web/licenses` and make sure the build includes it, as with EarthSHAB.
- Photos, videos and names from school launches stay out of the repository and the site.

## Version

The number is in `Cargo.toml`, and the window and the site take it from there. `README.md` repeats it, and the build checks that they agree. Raise it before publishing something users would notice: the last part for fixes, the middle part for anything new.

## Checks & Releases

- Run `scripts/check-all.sh` before every commit.
- Ask before committing, pushing, tagging, or publishing.
