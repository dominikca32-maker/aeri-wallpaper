# Aeri Wallpaper

[English](README.md) · **Deutsch**

**Dein Windows-Desktop in den Farben des Lieds, das gerade läuft.** Hintergrund und Balken von [Aeri](https://github.com/grapedjuice/aeri), einer App für YouTube Music, hinter den Symbolen, auf allen Bildschirmen und sehr sparsam.

![Der Hintergrund zu einem erfundenen Lied](docs/dusk.png)

- **Die Farben des Covers**, langsam fließend, mit weichem Übergang von Lied zu Lied.
- **Balken zur Musik**, nur aus dem Ton von Aeri, nicht von Spielen oder Anrufen.
- **Cover mit Titel und Künstler** in der Mitte.
- **Geht mit Automix mit:** Mit [Aeri Automix](https://github.com/dominikca32-maker/aeri-automix) wechseln Cover und Farben zusammen mit den Liedern, in der Ansicht, die in Aeri eingestellt ist.
- **Kein grelles Weiß:** Weiße und graue Cover werden dunkel und warm.
- **Dein Hintergrundbild bleibt unverändert.** Ist Aeri zu, ist es wieder da.
- **Sparsam:** Bei Pause, hinter Fenstern und bei gesperrtem Bildschirm wird nichts gezeichnet. Sonst waren es auf dem PC, auf dem es entstand, rund 2 % eines Prozessorkerns.

## So sieht der Wechsel aus

Mit [Aeri Automix](https://github.com/dominikca32-maker/aeri-automix) geht der Desktop bei jedem Übergang mit, in der Ansicht, die dort eingestellt ist. Das offizielle Aeri hat kein Automix, dort blenden die Farben beim Liedwechsel über. Alle Bilder zeigen das echte Programm mit erfundenen Liedern.

**Cover-Stapel**

![Das nächste Cover kommt hinter dem alten hervor, der Desktop wird von warmem Rot zu Grün](docs/transition.gif)

| Klein wird groß | Nur eine Zeile |
| :---: | :---: |
| ![Das kleine nächste Cover wächst, das alte verschwindet](docs/transition-grow.gif) | ![Eine Zeile nennt das nächste Lied, dann wechselt das Cover an Ort und Stelle](docs/transition-line.gif) |

<details>
<summary><b>Mehr Bilder</b></summary>

![Ein lila Lied](docs/screenshot-bloom.png)
![Ein warmes Lied](docs/screenshot-lanterns.png)
![Das nächste Lied steht über dem Cover](docs/screenshot-next-line.png)
![Ein blaugrünes Lied](docs/reef.png)

</details>

## Loslegen

1. `aeri-wallpaper.exe` unter [Releases](https://github.com/dominikca32-maker/aeri-wallpaper/releases) herunterladen und in einen eigenen Ordner legen. Es gibt kein Installationsprogramm. Die exe ist nicht signiert, Windows warnt beim ersten Start deshalb vielleicht.
2. In Aeri in den Einstellungen unter **Verbindungen** den Schalter **Stream Deck** einschalten. Von dort kommen Lied und Cover, ein Stream Deck brauchst du nicht.
3. Starten. Alles Weitere steht im Menü des Balken-Symbols neben der Uhr.

Nötig ist Windows 11 oder Windows 10 ab Version 2004. Entstanden und getestet ist es nur unter Windows 11. Läuft die Musik auf einem Chromecast-Lautsprecher, gibt es Balken nur mit [Aeri Automix](https://github.com/dominikca32-maker/aeri-automix). Mit dem offiziellen Aeri siehst du die Farben ohne Balken.

Einstellungen stehen in `aeri-wallpaper.ini` neben der exe, Meldungen in `aeri-wallpaper.log`. Aus dem Internet holt das Programm nur das Cover, von der Adresse, die Aeri nennt.

## Von außen schalten

Für ein Stream Deck oder eine Verknüpfung: `aeri-wallpaper.exe --switch background`, oder `bars`, `pulse`, `cover`. Jeder Aufruf schaltet um. Rückgabe 0: abgeschickt, 1: läuft nicht, 2: unbekanntes Wort. `--exit` beendet es.

## Auch die Lampen?

[Aeri Room Ambience](https://github.com/dominikca32-maker/aeri-room-ambience) bringt dieselben Farben auf deine Lampen. Beide Programme laufen auch einzeln. [Alles in einem Download](https://github.com/dominikca32-maker/aeri-all-in-one), mit einer Aeri-Version, die Lieder wie ein DJ mischt.

## Lizenz

GPL-3.0, siehe [LICENSE](LICENSE). Farben, Hintergrund und Balken sind aus Aeri übertragen (GPL-3.0), weitere Quellen stehen in [THIRD_PARTY.md](THIRD_PARTY.md). Dies ist ein inoffizielles Zusatzprogramm, es stammt nicht von den Entwicklern von Aeri.
