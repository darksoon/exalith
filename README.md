<p align="center"><img src="crates/app/icons/128x128@2x.png" width="128" alt=""></p>

# Exalith

**One item, one answer.** A small overlay for Path of Exile 2 on Windows and Linux, in German and English.
[Deutsche Fassung](README.de.md)

Hover an item, press one key, and Exalith tells you what to do with it:

| Answer | Means |
|---|---|
| **Wear it** | Better than what you have on, and nothing important gets lost |
| **Careful** | Better, but for example your fire resistance drops below the cap |
| **Sell it** | Nothing for your build, but worth money. Two prices: quick, and if you wait |
| **Leave it** | Neither |

There are never more than three reasons. The numbers come from Path of Building's own calculation of *your* build
and from real listings on the trade site.

The same key works on **waystones**: Exalith calculates every dangerous line in your build and says how much less you can
take, how much longer fights last and which line is to blame. Effects without a number (curses, ground effects) are listed separately.

You can [click through all of this in your browser](https://exalith.sven-neurath.de/en/try/), with recorded answers and without installing anything.

The **upgrade planner** works the other way round. Say what you are missing (damage, toughness, resistances) and what
you want to spend. It searches every slot, calculates real listings in your build and ranks them by gain per Divine.

The **advisor** opens with F6 in the game, at the right edge. It shows your biggest weak spots, the three steps that help
you most (passives, gems, runes, anoints) and what they do, what counts on your weapon, and how your damage grows with the gem level. The app has the longer version under
“Character”. It is based on the build you loaded. Pick a build you saved in Path of Building and Exalith follows the
file: save there again and everything is up to date.

Following a **guide**? Drag its `.build` file, or a ZIP with several stages, into “Guide”. Exalith picks the stage for your
level, names the next passives, gems and items you still need, and can put the guide into the game's own build planner. You can
also paste a Path of Building code or link to compare stats, gems and gear modifiers.

**My stash**: hover an item and press F7 to keep it. Exalith tells you from which level it belongs in your build.
With the currency tab open and the mouse next to it, F7 reads all amounts at once.
It also looks up prices, one after the other, adds them up and remembers them, so you see what rises and falls.
Enter your account name to add everything you offer publicly. The rest you keep one by one: the game does not share the
stash of PoE 2, and its rules allow one item per key press.
If you like, connect the app to your account on the website and see your stash there too. This is off until you add a key.

![Character in Exalith](site/character-en.webp)

The **trade search** understands German and English: type “ruby ri” or “fire res”, pick the suggestion, search. Next to
every offer you see what it does for your build. Exalith answers identical searches from its own memory for five
minutes, and keeps the lists of item names and leagues for four hours. “Reload” asks again right away.

![Trade search in Exalith](site/handel-en.webp)

## Share builds

[exalith.sven-neurath.de/en/builds](https://exalith.sven-neurath.de/en/builds/) turns a Path of Building code into a link with passive
tree, gems and gear, in German and English, without an account. Whoever opens it can download the build as a `.build` file for the
game, copy the code or paste the link into Exalith. Creators can add a profile with their channels.
The [planner](https://exalith.sven-neurath.de/en/planner/) sets points on the shortest path, sums up all stats and exports to Path of Building and the game.
Every build can become a guide: own texts per section and stage, links to gems and passives with tooltips, YouTube and Twitch, and what to pick in each act.
The [act list](https://exalith.sven-neurath.de/en/acts/) shows every permanent campaign bonus.
An optional account (Steam sign-in) keeps your own and saved builds on every device.

The pages live in `web/` (Cloudflare Worker with D1) and `site/`. Run them locally with `npx wrangler d1 migrations apply exalith
--local` and `npx wrangler dev`; `.dev.vars` needs `TURNSTILE_SITEKEY`, `TURNSTILE_SECRET` (Cloudflare's test keys work),
`ADMIN_KEY` and an empty `JURISDICTION`. `web/tools/repoe.sh <folder>` fetches the game texts and
`python3 web/tools/data.py <tree export folder> <text folder>` (needs Pillow) rebuilds `site/data/` and `site/tree/`.
Run `web/tools/items.py` after it: it rebuilds the item art in `site/items/`, the item names and the list of goods on the currency exchange.

## Status

Beta. Download it for Windows and Linux under [Releases](https://github.com/darksoon/exalith/releases). The item card has run in the real game, most of the rest has not yet. Expect
rough edges and please [report them](https://github.com/darksoon/exalith/issues). The [changelog](CHANGELOG.md) says what is known.

## Build it

You need Rust 1.95 or newer. On Debian or Ubuntu also:

```sh
sudo apt install libwebkit2gtk-4.1-dev libayatana-appindicator3-dev libxdo-dev build-essential cmake
```

```sh
cargo run --release -p exalith-app          # the app
cargo run --release -- check item.txt --build "https://pobb.in/…" --lang en
cargo run --release -- plan --build build.txt --budget 2 --goal damage --lang en
```

On Linux the game runs through Proton as an X11 window, and Exalith uses the same path. That works on X11 and on
Wayland desktops with XWayland. Some Wayland desktops may still keep the card behind a fullscreen game; use
borderless window mode there.

## What it does not do

- It doesn't read the game's memory or network traffic, and it doesn't automate anything. One key press copies
  one item, the same as pressing Ctrl+C yourself, and only while the game is in front.
- It looks at the screen only when you press F7 with nothing or with currency under the mouse. It then takes one picture
  of the game window, reads the amounts in the currency tab on your computer and discards the picture. It is never saved
  or sent. You can turn this off in the settings.
- Game files stay closed until you turn on “Follow where I play” in the settings. Exalith then reads the log `Client.txt`,
  but only area and level. Chat and everything else is dropped at once, nothing is stored or sent.
- It sends nothing about you anywhere. Your build and settings stay on your computer. The trade site receives a
  search and supplies the lists of item names and leagues. Exchange rates come from web.poecdn.com (GGG). If you open
  the price history on a card, the Exalith website is asked for that one currency item, nothing else is sent. A build link
  you paste is loaded from that site, for example pobb.in.
  At startup Exalith asks GitHub for the latest version, unless you turn that off. Only you can publish a build, on the website.
- Prices are asking prices, never confirmed sales. The trade search is not an officially documented interface, so it
  can change or stop working. Exalith keeps to its rate limits.

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md). Please report security problems [privately](SECURITY.md).

## Licence

[GPL-3.0-or-later](LICENSE). Built on the work of others, above all Valtrix and Path of Building Community:
[THIRD-PARTY.md](THIRD-PARTY.md).

This product isn't affiliated with or endorsed by Grinding Gear Games in any way.
