# Aeri Wallpaper

[English](README.md) · **Deutsch**

**Die Coverfarben und Balken von [Aeri](https://github.com/grapedjuice/aeri) als Windows-Hintergrund.** Hinter den Symbolen, auf allen Bildschirmen und sehr sparsam.

![Der Hintergrund zu einem erfundenen Lied](docs/dusk.png)

- **Die Farben des Covers**, langsam fließend, mit weichem Übergang von Lied zu Lied.
- **Balken zur Musik**, nur aus dem Ton von Aeri, nicht von Spielen oder Anrufen.
- **Cover mit Titel und Künstler** in der Mitte.
- **Geht mit Automix mit:** Hat dein Aeri das und kündigt es die Übergänge an, wechseln Cover und Farben zusammen mit den Liedern, in der Ansicht, die in Aeri eingestellt ist.
- **Kein grelles Weiß:** Weiße und graue Cover werden dunkel und warm.
- **Dein Hintergrundbild bleibt unverändert.** Ist Aeri zu, ist es wieder da.
- **Sparsam:** Bei Pause, hinter Fenstern und bei gesperrtem Bildschirm wird nichts gezeichnet. Sonst waren es auf dem PC, auf dem es entstand, rund 2 % eines Prozessorkerns.

## Loslegen

1. `aeri-wallpaper.exe` unter [Releases](https://github.com/dominikca32-maker/aeri-wallpaper/releases) herunterladen und in einen eigenen Ordner legen. Es gibt kein Installationsprogramm. Die exe ist nicht signiert, Windows warnt beim ersten Start deshalb vielleicht.
2. In Aeri in den Einstellungen unter **Verbindungen** den Schalter **Stream Deck** einschalten. Von dort kommen Lied und Cover.
3. Starten. Alles Weitere steht im Menü des Balken-Symbols neben der Uhr.

Nötig ist Windows 11 oder Windows 10 ab Version 2004. Entstanden und getestet ist es nur unter Windows 11. Spielt Aeri auf einem Lautsprecher im Netzwerk, gibt es am PC keinen Ton: Balken gibt es dann nur mit einem Aeri, das sie selbst schickt, sonst siehst du die Farben ohne Balken.

Einstellungen stehen in `aeri-wallpaper.ini` neben der exe, Meldungen in `aeri-wallpaper.log`. Aus dem Internet holt das Programm nur das Cover, von der Adresse, die Aeri nennt.

## Von außen schalten

Für ein Stream Deck oder eine Verknüpfung: `aeri-wallpaper.exe --switch background`, oder `bars`, `pulse`, `cover`. Jeder Aufruf schaltet um. Rückgabe 0: abgeschickt, 1: läuft nicht, 2: unbekanntes Wort. `--exit` beendet es.

## Auch die Lampen?

[Aeri Room Ambience](https://github.com/dominikca32-maker/aeri-room-ambience) bringt dieselben Farben auf deine Lampen. Beide Programme laufen auch einzeln.

## Lizenz

GPL-3.0, siehe [LICENSE](LICENSE). Farben, Hintergrund und Balken sind aus Aeri übertragen (GPL-3.0), weitere Quellen stehen in [THIRD_PARTY.md](THIRD_PARTY.md). Dies ist ein inoffizielles Zusatzprogramm, es stammt nicht von den Entwicklern von Aeri.
