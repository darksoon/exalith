# Valtrix

Kopie einzelner Crates aus <https://github.com/dvxzr/poe2-valtrix>,
Commit 5e2c0155dceda8049c469174ba1b90f28c5cc994 (Version 0.2.32), MIT-Lizenz, © 2026 Artem Stasiuk.
Der Quellcode ist unverändert bis auf diese Ergänzungen: `stat_defs()` in `valtrix-poe-data/src/trade_data.rs`, das Feld
`lineage` je Unterstützungsgemme, `lines` (Wirkung in Worten) und die Funktionen `runes()`, `map()` und `tree()`; Bäume aus älteren Patches werden beim Laden auf den neuesten umgeschrieben; `choose()` und `main_group()` (an welchem Skill gemessen wird); Quest-Belohnungen aus Builds bis Path of Building 0.26 werden auf die heutigen Knoten übertragen; das Rechenpaket `pob.pack` stammt aus Path of Building 0.28.0 (bei Valtrix 0.26.0); alle in `valtrix-pobcalc` (`api.lua`, `lib.rs`); dazu `twins()` (`trade_data.rs`) und `required_stats()` (`trade.rs`): Eigenschaften mit mehreren Kennungen werden gemeinsam gesucht; `for_league()` (`trade.rs`): laufende Anfragen behalten beim Ligawechsel ihre Liga; eine Wartezeit der Handelsseite gilt höchstens einen Tag (`ratelimit.rs`); mehrzeilige Eigenschaften werden als Ganzes übersetzt (`client_lang.rs`); der Beschreibungstext normaler Items gilt nicht als Eigenschaft (`parser.rs`); `lost_offhand()` und was in eine leere zweite Hand passt (`api.lua`); `without()`, die höchste Anforderung je Attribut (`need_…`) sowie Attribute und Anforderung eines verglichenen Items (`own`, `needs`) und was Path of Building am ersetzten einzigartigen Item nicht mitrechnet (`uncounted`) und welche Eigenschaften an einer nicht erfüllten Bedingung hängen (`idle`; `api.lua`, `lib.rs`); Juwelen zählen nur in freigeschalteten Fassungen (`api.lua`); verderbte Items werden unter allen gesucht, normale Basen mit ihren Fassungen (`filters.rs`); die Bewertung hört auf, sobald genug Gleichwertiges gefunden ist, und verlangt ohne wertvolle Zeile alle bis auf eine (`valuation.rs`); „Exceptional“ und seine Übersetzungen vor der Basis werden erkannt (`parser.rs`, `client_lang.rs`). In den Cargo.toml-Dateien stehen Lizenz, Autor und Repository jetzt fest,
weil sie vorher aus dem Workspace kamen.

Lizenztext: [LICENSE](LICENSE). Übernommen: poe-data, pricecheck, economy (nur für Tests),
build, pobcalc und die Testdaten.

Lizenzen der darin enthaltenen Fremddaten stehen in den SOURCE.txt- und LICENSE-Dateien der Crates.
