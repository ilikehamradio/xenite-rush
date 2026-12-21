# Xenite Rush

A top-down 2D space mining game. Shoot asteroids, scoop up the ore, and sell it
at a station. Spend the money on upgrades, new hulls and special gear, take
contracts, and deal with rival miners and pirates who want the same rocks.

Inspired by the shareware space games of the early 2000s.

## Download

Grab the latest build from the [releases page](https://github.com/ilikehamradio/xenite-rush/releases/latest):

- **Linux AppImage**: `Xenite_Rush-*-x86_64.AppImage`. Make it executable and run it.
  It supports in-place updates through [Gear Lever](https://flathub.org/apps/it.mijorus.gearlever)
  or AppImageUpdate.
- **Debian / Ubuntu**: `xenite-rush_*_amd64.deb` (`sudo apt install ./xenite-rush_*.deb`)
- **Fedora / openSUSE**: `xenite-rush-*.x86_64.rpm` (`sudo dnf install ./xenite-rush-*.rpm`)
- **Windows**: `Xenite_Rush-*-windows-x86_64.exe`. It's a single file with no installer.
  Windows SmartScreen may warn about an unsigned app; choose "More info" then "Run anyway".

## Building

You need a Rust toolchain (edition 2024, so Rust 1.85 or newer).

```sh
cargo run --release
```

On Linux the game uses native Wayland and falls back to X11. Audio needs ALSA
development headers (`alsa-lib` / `libasound2-dev`) at build time.

## Controls

| Key | Action |
| --- | --- |
| W / Up | Thrust |
| S / Down | Reverse thrust |
| A, D / Left, Right | Turn |
| Shift + W | Boost (once Afterburner is fitted) |
| Space | Fire lasers |
| F | Fire homing missile (once fitted) |
| E | Dock at a nearby station |
| T | Call a tow when out of fuel |
| Tab | Sector map |
| P / Esc | Pause |
| M | Mute |

Saves go to `$XDG_DATA_HOME/xenite-rush/save.json` (usually
`~/.local/share/xenite-rush/`), or `%APPDATA%\xenite-rush\` on Windows.

## Credits

All ship, station and asteroid art is generated procedurally when the game starts.
Sound effects are CC0, from Kenney and OpenGameArt; see
[assets/sfx/SOURCES.md](assets/sfx/SOURCES.md).

`vendor/miniquad` is a copy of [miniquad](https://github.com/not-fl3/miniquad)
(MIT/Apache-2.0) with a Wayland window-resize fix.

## License

GPL-3.0-or-later. See [LICENSE](LICENSE).
