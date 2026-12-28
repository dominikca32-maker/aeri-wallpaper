# Aeri Wallpaper

**English** · [Deutsch](README.de.md)

**[Aeri](https://github.com/grapedjuice/aeri)'s cover colours and visualizer as your Windows desktop background.** Behind the icons, on every screen, and light enough to forget about.

![The background for a made-up song](docs/dusk.png)

- **The cover's colours**, slowly flowing, crossfading from song to song.
- **Bars to the music**, from Aeri's sound only, not from games or calls.
- **Cover with title and artist** in the middle.
- **Goes along with Automix:** if your Aeri has it and announces its mixes, covers and colours move over while the songs do, in the look you chose in Aeri.
- **No glare:** white and grey covers become dark, warm light instead of a white screen.
- **Your wallpaper stays untouched.** Close Aeri and it is back.
- **Light:** nothing is drawn while the music is paused, windows cover the desktop, or the screen is locked. Otherwise about 2 % of one processor core on the PC it was made on.

![Another made-up song](docs/reef.png)

## Start

1. Download `aeri-wallpaper.exe` from [Releases](https://github.com/dominikca32-maker/aeri-wallpaper/releases) into a folder of its own. There is no installer. The exe is not signed, so Windows may warn about it the first time.
2. In Aeri, open the settings, **Connections**, and switch on **Stream Deck**. The song and cover come from there.
3. Start it. Everything else is in the menu of the bars symbol beside the clock.

Needs Windows 11, or Windows 10 from version 2004. It was made and tested on Windows 11 only. If Aeri plays on a speaker in the network, there is no sound on the PC: bars then only show with an Aeri that sends them itself, otherwise you get the colours without bars.

Settings are kept in `aeri-wallpaper.ini` beside the exe, messages in `aeri-wallpaper.log`. The only thing it fetches from the internet is the cover, from the address Aeri gives.

## Switching from outside

For a Stream Deck or a shortcut: `aeri-wallpaper.exe --switch background`, or `bars`, `pulse`, `cover`. Every call switches over. Exit code 0: sent, 1: not running, 2: unknown word. `--exit` ends it.

## Lamps too?

[Aeri Room Ambience](https://github.com/dominikca32-maker/aeri-room-ambience) puts the same colours on your lamps. Both work on their own.

## Build

With [Rust](https://rustup.rs) (MSVC): `cargo build --release`, `cargo test`. `python test/covers.py <exe> <empty folder>` (needs Pillow) plays Aeri with made-up songs; it runs on a hidden desktop and draws the pictures above.

## License

GPL-3.0, see [LICENSE](LICENSE). Colours, background and bars are ported from Aeri (GPL-3.0); other sources are in [THIRD_PARTY.md](THIRD_PARTY.md). This is an unofficial add-on, not made by or connected with Aeri's developers.
