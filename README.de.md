<p align="center"><img src="crates/app/icons/128x128@2x.png" width="128" alt=""></p>

# Exalith

**Ein Item, eine Antwort.** Ein kleines Overlay für Path of Exile 2 unter Windows und Linux, auf Deutsch und Englisch.
[English version](README.md)

Maus über ein Item, eine Taste drücken, und Exalith sagt dir, was du damit machst:

| Antwort | Heißt |
|---|---|
| **Anziehen** | Besser als das, was du trägst, und nichts Wichtiges geht verloren |
| **Vorsicht** | Besser, aber zum Beispiel fällt deine Feuerresistenz unter das Limit |
| **Verkaufen** | Nichts für deinen Build, aber Geld wert. Zwei Preise: schnell weg oder mit Geduld |
| **Liegen lassen** | Weder noch |

Mehr als drei Gründe gibt es nie. Die Zahlen kommen aus der Rechnung von Path of Building für *deinen* Build und aus
echten Angeboten der Handelsseite.

Dieselbe Taste geht auch auf **Wegsteinen**: Exalith rechnet jede gefährliche Zeile in deinem Build durch und sagt, wie viel
weniger du aushältst, wie viel länger Kämpfe dauern und welche Zeile schuld ist. Was keine Zahl hat (Flüche, Bodeneffekte), steht extra da.

Das alles kannst du [im Browser durchklicken](https://exalith.sven-neurath.de/try/), mit aufgezeichneten Antworten und ohne Installation.

Der **Upgrade-Planer** geht den umgekehrten Weg. Du sagst, was dir fehlt (Schaden, Überleben, Resistenzen) und was es
kosten darf. Er sucht für jeden Platz, rechnet echte Angebote in deinem Build durch und sortiert nach Gewinn pro Divine.

Der **Berater** öffnet sich mit F6 im Spiel, am rechten Rand. Er zeigt deine größten Schwachstellen, die drei Schritte, die
dir am meisten bringen (Passive, Gemmen, Runen, Salbung) samt dem, was sie tun, was auf deiner Waffe zählt und wie dein Schaden mit der Gemmenstufe wächst. In der App steht
dasselbe ausführlicher unter „Charakter“. Grundlage ist der Build, den du geladen hast. Wählst du einen in Path
of Building gespeicherten Build, folgt Exalith der Datei: dort speichern, und alles ist wieder aktuell.

Du folgst einem **Guide**? Zieh seine `.build`-Datei oder ein ZIP mit mehreren Etappen in den Reiter „Guide“. Exalith nimmt die Etappe
für deine Stufe, nennt die nächsten Passive, Gemmen und Items und legt den Guide auf Wunsch in den Build-Planer des Spiels.
Mit einem Path-of-Building-Code oder Link vergleichst du Werte, Gemmen und Eigenschaften der Ausrüstung.

**Meine Kiste**: Maus über ein Item, F7 drücken, und Exalith merkt es sich und sagt dir, ab welcher Stufe es in deinen Build gehört.
Ist die Währungstruhe offen und die Maus daneben, liest F7 alle Mengen auf einmal.
Exalith holt nach und nach die Preise, zählt sie zusammen und merkt sie sich, du siehst also, was steigt und fällt.
Mit deinem Kontonamen kommt alles dazu, was du öffentlich anbietest. Den Rest merkst du dir einzeln: Das Spiel gibt die Truhe
von PoE 2 nicht heraus, und seine Regeln erlauben ein Item je Tastendruck.
Wer will, verbindet die App mit seinem Konto auf der Website und sieht die Kiste auch dort. Das ist aus, bis du einen Schlüssel einträgst.

![Charakter in Exalith](site/charakter-de.webp)

Die **Handelssuche** versteht Deutsch und Englisch: „rubinr“ oder „feuerwid“ tippen, Vorschlag nehmen, suchen. Neben
jedem Angebot steht, was es deinem Build bringt. Gleiche Suchen beantwortet Exalith fünf Minuten lang aus dem eigenen
Speicher, die Listen mit Itemnamen und Ligen vier Stunden lang. „Neu laden“ fragt sofort neu.

![Handelssuche in Exalith](site/handel-de.webp)

## Builds teilen

Auf [exalith.sven-neurath.de/builds](https://exalith.sven-neurath.de/builds/) wird aus einem Path-of-Building-Code ein Link mit
Passivbaum, Gemmen und Ausrüstung, auf Deutsch und Englisch, ohne Konto. Wer ihn öffnet, lädt den Build als `.build`-Datei für das
Spiel herunter, kopiert den Code oder fügt den Link in Exalith ein. Creator können ein Profil mit ihren Kanälen anlegen.
Der [Planer](https://exalith.sven-neurath.de/planner/) setzt Punkte auf dem kürzesten Weg, zählt alle Werte zusammen und gibt den Baum an Path of Building und das Spiel weiter.
Aus jedem Build kann ein Guide werden: eigene Texte je Abschnitt und Phase, Links zu Gemmen und Passiven mit Tooltips, YouTube und Twitch, und was man in welchem Akt wählt.
Die [Akte-Liste](https://exalith.sven-neurath.de/acts/) zeigt alle dauerhaften Boni der Kampagne.
Mit einem freiwilligen Konto (Steam) hast du eigene und gemerkte Builds auf jedem Gerät.

Die Seiten liegen in `web/` (Cloudflare Worker mit D1) und `site/`. Lokal starten sie mit `npx wrangler d1 migrations apply exalith
--local` und `npx wrangler dev`. `.dev.vars` braucht `TURNSTILE_SITEKEY`, `TURNSTILE_SECRET` (die Testschlüssel von Cloudflare gehen),
`ADMIN_KEY` und ein leeres `JURISDICTION`. `web/tools/repoe.sh <Ordner>` holt die Spieltexte, und
`python3 web/tools/data.py <Ordner mit dem Baum> <Ordner mit den Texten>` (braucht Pillow) baut `site/data/` und `site/tree/` neu.
Danach baut `web/tools/items.py` die Itembilder in `site/items/`, die Itemnamen und die Liste der Börsenwaren neu.

## Stand

Beta. Den Download für Windows und Linux gibt es unter [Releases](https://github.com/darksoon/exalith/releases). Die Karte zum Item lief schon im echten
Spiel, der Rest zum großen Teil noch nicht. Es kann also haken. Bitte [melde](https://github.com/darksoon/exalith/issues), was nicht klappt. Was wir schon wissen, steht im [Änderungsverlauf](CHANGELOG.md).

## Selbst bauen

Du brauchst Rust 1.95 oder neuer. Unter Debian oder Ubuntu außerdem:

```sh
sudo apt install libwebkit2gtk-4.1-dev libayatana-appindicator3-dev libxdo-dev build-essential cmake
```

```sh
cargo run --release -p exalith-app          # die App
cargo run --release -- check item.txt --build "https://pobb.in/…"
cargo run --release -- plan --build build.txt --budget 2 --goal damage
```

Unter Linux läuft das Spiel über Proton als X11-Fenster, und Exalith nimmt denselben Weg. Das klappt unter X11 und
auf Wayland-Desktops mit XWayland. Manche Wayland-Desktops halten die Karte trotzdem hinter einem Vollbildspiel, dort
hilft der randlose Fenstermodus.

## Was es nicht tut

- Es liest weder Speicher noch Netzverkehr des Spiels und automatisiert nichts. Ein Tastendruck kopiert
  ein Item, genau wie Strg+C von Hand, und nur, solange das Spiel vorne ist.
- Den Bildschirm sieht es nur an, wenn du F7 drückst und dabei nichts oder Währung unter der Maus liegt. Dann macht es ein
  Bild vom Spielfenster, liest die Mengen der Währungstruhe auf deinem Rechner ab und verwirft das Bild. Es wird nie
  gespeichert oder verschickt. In den Einstellungen lässt sich das abschalten.
- Spieldateien bleiben zu, bis du in den Einstellungen „Mitlesen, wo ich spiele“ einschaltest. Dann liest Exalith das Log
  `Client.txt`, aber nur Gebiet und Stufe. Chat und alles andere wird sofort verworfen, nichts gespeichert oder verschickt.
- Es schickt nichts über dich weg. Build und Einstellungen bleiben auf deinem Rechner. Die Handelsseite bekommt eine
  Suche und liefert die Listen der Itemnamen und Ligen. Wechselkurse kommen von web.poecdn.com (GGG). Ein eingefügter
  Build-Link wird bei der jeweiligen Seite geladen, zum Beispiel pobb.in. Beim Start fragt
  Exalith bei GitHub nach der neuesten Version, das lässt sich abschalten. Einen Build veröffentlichst nur du selbst, auf der Website.
- Preise sind Angebotspreise, nie bestätigte Verkäufe. Die Handelssuche ist keine offiziell dokumentierte
  Schnittstelle, sie kann sich ändern oder ausfallen. Exalith hält ihre Anfragelimits ein.

## Lizenz

[GPL-3.0-or-later](LICENSE). Gebaut auf der Arbeit anderer, vor allem Valtrix und Path of Building Community:
[THIRD-PARTY.md](THIRD-PARTY.md).

This product isn't affiliated with or endorsed by Grinding Gear Games in any way.
