# Third-party notices

Exalith itself is licensed under GPL-3.0-or-later. It contains or is built on:

| Part | Where | Copyright | Licence |
|---|---|---|---|
| [Valtrix](https://github.com/dvxzr/poe2-valtrix): item parser, trade search, price model, Path of Building bridge | `vendor/valtrix` | © 2026 Artem Stasiuk | MIT, `vendor/valtrix/LICENSE` |
| [Path of Building Community (PoE 2)](https://github.com/PathOfBuildingCommunity/PathOfBuilding-PoE2), bundled calculation engine | `vendor/valtrix/crates/valtrix-pobcalc/assets/pob.pack` | © 2016 David Gowor | MIT, `LICENSE-PathOfBuilding.md` next to it.  Contains `base64.lua` (LGPL), unmodified and in source form |
| [Exiled Exchange 2](https://github.com/Kvan7/Exiled-Exchange-2): game text tables, test items | `vendor/valtrix/crates/valtrix-poe-data/data`, `site/data/de.json`, `vendor/valtrix/tests/fixtures/items/ee2` | © 2020 Alexander Drozdov | MIT, `LICENSE-EE2` next to the test items |
| [poe2pricer](https://github.com/saxe78/poe2pricer): the list of waystone lines in German and English | `crates/core/src/waystone.rs` | © 2026 saxe78, texts © Grinding Gear Games | MIT, `crates/app/licenses/poe2pricer.txt` |
| [NeverSink's item filter for Path of Exile 2](https://github.com/NeverSinkDev/NeverSink-Filter-for-PoE2) 1.0.3b, the part below our own rules | `crates/core/data/filter-*.gz`, unmodified; the app downloads the current version when it writes a filter | © 2026 NeverSink | MIT, `crates/core/data/NeverSink-LICENSE.txt` and at the top of every filter |
| [LuaJIT](https://luajit.org) and [luajit-src](https://github.com/mlua-rs/luajit-src-rs) | `vendor/luajit-src` | © Mike Pall, Aleksandr Orlenko and others | MIT, `LICENSE` and `luajit2/COPYRIGHT` |
| Steam sign-in button | `site/steam.png` | © Valve Corporation, used unmodified as [Valve asks](https://steamcommunity.com/dev) | Not covered by our GPL |
| [Barlow Semi Condensed](https://github.com/jpt/barlow) | `crates/app/ui/fonts`, `site/fonts` | © 2017 The Barlow Project Authors | SIL OFL 1.1, `OFL.txt` next to it |
| [Cinzel](https://github.com/NDISCOVER/Cinzel) | `crates/app/ui/fonts`, `site/fonts` | © 2020 The Cinzel Project Authors | SIL OFL 1.1, `OFL-Cinzel.txt` next to it |
| [RePoE](https://github.com/repoe-fork/poe2): exported game texts and gem data in German and English | `site/data`, `crates/core/data/weapons.tsv` | Tool © its authors, texts © Grinding Gear Games | Tool MIT |
| [Path of Building Community (PoE 2)](https://github.com/PathOfBuildingCommunity/PathOfBuilding-PoE2): list of unique items | `site/data/uniques.json` | © 2016 David Gowor, texts © Grinding Gear Games | MIT |
| [Official passive tree export](https://github.com/grindinggear/poe2-skilltree-export): tree data, icons, frames and class art | `site/data/tree*.json`, `site/tree` | © Grinding Gear Games | **Not covered by our GPL.** No licence file; used unmodified in content for this free, non-commercial fan project under GGG's [developer terms](https://www.pathofexile.com/developer/docs) |
| [Official atlas tree export](https://github.com/grindinggear/atlastree-export): atlas icons, frames and background | `site/atlas`, `crates/app/ui/atlas` | © Grinding Gear Games | **Not covered by our GPL.** Same terms as above. Cut into sheets by `web/tools/atlas.py` |

The licence texts of all Rust dependencies are in `crates/app/licenses/Rust.txt`, made with `cargo about`; CI checks the licences with `cargo deny`.
Installed copies of Exalith have all texts in the folder `licenses`.

Logo, icons and illustrations were made for this project with an image generator and by hand.

Game texts, item names and the images in `site/tree`, `site/atlas` and `crates/app/ui/atlas` are © Grinding Gear Games.
**This product isn't affiliated with or endorsed by Grinding Gear Games in any way.**
