# Valtrix

Kopie einzelner Crates aus <https://github.com/dvxzr/poe2-valtrix>,
Commit 5e2c0155dceda8049c469174ba1b90f28c5cc994 (Version 0.2.32), MIT-Lizenz, © 2026 Artem Stasiuk.
Der Quellcode ist unverändert bis auf diese Ergänzungen: `stat_defs()` in `valtrix-poe-data/src/trade_data.rs`, das Feld
`lineage` je Unterstützungsgemme, `lines` (Wirkung in Worten) und die Funktionen `runes()`, `map()` und `tree()`; Bäume aus älteren Patches werden beim Laden auf den neuesten umgeschrieben; alle in `valtrix-pobcalc` (`api.lua`, `lib.rs`); dazu `twins()` (`trade_data.rs`) und `required_stats()` (`trade.rs`): Eigenschaften mit mehreren Kennungen werden gemeinsam gesucht. In den Cargo.toml-Dateien stehen Lizenz, Autor und Repository jetzt fest,
weil sie vorher aus dem Workspace kamen.

Lizenztext: [LICENSE](LICENSE). Übernommen: poe-data, pricecheck, economy (nur für Tests),
build, pobcalc und die Testdaten.

Lizenzen der darin enthaltenen Fremddaten stehen in den SOURCE.txt- und LICENSE-Dateien der Crates.
