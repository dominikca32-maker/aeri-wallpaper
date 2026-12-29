# Aeri Wallpaper

**English** · [Deutsch](README.de.md)

**Your Windows desktop in the colours of the song that's playing.** The background and visualizer of [Aeri](https://github.com/grapedjuice/aeri), a YouTube Music app, behind the icons, on every screen, and light enough to forget about.

![The background for a made-up song](docs/dusk.png)

- **The cover's colours**, slowly flowing, crossfading from song to song.
- **Bars to the music**, from Aeri's sound only, not from games or calls.
- **Cover with title and artist** in the middle.
- **Goes along with Automix:** with [Aeri Automix](https://github.com/dominikca32-maker/aeri-automix), covers and colours move over while the songs do, in the look you chose in Aeri.
- **No glare:** white and grey covers become dark, warm light instead of a white screen.
- **Your wallpaper stays untouched.** Close Aeri and it is back.
- **Light:** nothing is drawn while the music is paused, windows cover the desktop, or the screen is locked. Otherwise about 2 % of one processor core on the PC it was made on.

## Watch it change

With [Aeri Automix](https://github.com/dominikca32-maker/aeri-automix), the desktop goes along with each mix, in the look you chose there. The official Aeri doesn't have it, there the colours crossfade when the song changes. All pictures show the real program with made-up songs.

**Stacked covers**

![The next cover moves out from behind the old one while the desktop turns from warm red to green](docs/transition.gif)

| Small to big | Just a line |
| :---: | :---: |
| ![The small next cover grows while the old one fades](docs/transition-grow.gif) | ![A line names the next song, then the cover fades in place](docs/transition-line.gif) |

<details>
<summary><b>More pictures</b></summary>

![A purple song](docs/screenshot-bloom.png)
![A warm song](docs/screenshot-lanterns.png)
![The next song is announced above the cover](docs/screenshot-next-line.png)
![A blue-green song](docs/reef.png)

</details>

## Start

1. Download `aeri-wallpaper.exe` from [Releases](https://github.com/dominikca32-maker/aeri-wallpaper/releases) into a folder of its own. There is no installer. The exe is not signed, so Windows may warn about it the first time.
2. In Aeri, open the settings, **Connections**, and switch on **Stream Deck**. The song and cover come from there; you don't need a Stream Deck.
3. Start it. Everything else is in the menu of the bars symbol beside the clock.

Needs Windows 11, or Windows 10 from version 2004. It was made and tested on Windows 11 only. If the music plays on a Chromecast speaker, the bars need [Aeri Automix](https://github.com/dominikca32-maker/aeri-automix). With the official Aeri you get the colours without bars.

Settings are kept in `aeri-wallpaper.ini` beside the exe, messages in `aeri-wallpaper.log`. The only thing it fetches from the internet is the cover, from the address Aeri gives.

## Switching from outside

For a Stream Deck or a shortcut: `aeri-wallpaper.exe --switch background`, or `bars`, `pulse`, `cover`. Every call switches over. Exit code 0: sent, 1: not running, 2: unknown word. `--exit` ends it.

## Lamps too?

[Aeri Room Ambience](https://github.com/dominikca32-maker/aeri-room-ambience) puts the same colours on your lamps. Both work on their own. [All of it in one download](https://github.com/dominikca32-maker/aeri-all-in-one), with a version of Aeri that mixes songs like a DJ.

## Build

With [Rust](https://rustup.rs) (MSVC): `cargo build --release`, `cargo test`. `python test/covers.py <exe> <empty folder>` (needs Pillow) plays Aeri with made-up songs; it runs on a hidden desktop and draws the pictures above.

## License

GPL-3.0, see [LICENSE](LICENSE). Colours, background and bars are ported from Aeri (GPL-3.0); other sources are in [THIRD_PARTY.md](THIRD_PARTY.md). This is an unofficial add-on, not made by or connected with Aeri's developers.
