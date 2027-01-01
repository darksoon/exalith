# Changelog

## 0.1.23 (Beta)

### Deutsch

**Herunterladen**
- Exalith meldet die neue Version selbst: auf „Aktualisieren und neu starten“ klicken.
- Windows: `Exalith_0.1.23_x64-setup.exe`. Der Installer hat kein Windows-Zertifikat. Wenn Windows warnt: „Weitere Informationen“, dann „Trotzdem ausführen“.
- Linux: `Exalith_0.1.23_amd64.AppImage` (ausführbar machen und starten) oder `Exalith_0.1.23_amd64.deb` für Debian und Ubuntu.

**Neu**
- Preis anpassen: Auf der Karte unter „Anpassen“ wählst du selbst, welche Werte zählen, ab welcher Höhe und ob nur dieselbe Basis gilt. „Neu suchen“ holt den Preis dafür. Solange die Auswahl offen ist, bleibt die Karte stehen.
- Verlauf: Bei Währung, Runen, Gemmen und allem anderen von der Währungsbörse zeigt die Karte den Kurs der letzten 7 Tage. Er kommt von der Exalith-Website, erst wenn du auf „Verlauf“ klickst. Für Ausrüstung gibt es keinen Verlauf.
- Beim Umschalten und wenn der Preis nachkommt, bleibt die Karte an ihrem Platz.

### English

**Download**
- Exalith tells you about the new version: choose “Update and restart”.
- Windows: `Exalith_0.1.23_x64-setup.exe`. The installer has no Windows certificate. If Windows warns you, choose “More info”, then “Run anyway”.
- Linux: `Exalith_0.1.23_amd64.AppImage` (make it executable and start it) or `Exalith_0.1.23_amd64.deb` for Debian and Ubuntu.

**New**
- Adjust the price: under “Adjust” on the card you choose which values count, from what roll, and whether only the same base counts. “Search again” gets the price for that. The card stays open while you choose.
- History: for currency, runes, gems and everything else on the currency exchange, the card shows the rate of the last 7 days. It comes from the Exalith website, and only when you click “History”. There is no history for gear.
- The card stays in place when you switch tabs and when the price arrives.

## 0.1.22 (Beta)

### Deutsch

**Herunterladen**
- Exalith meldet die neue Version selbst: auf „Aktualisieren und neu starten“ klicken.
- Windows: `Exalith_0.1.22_x64-setup.exe`. Der Installer hat kein Windows-Zertifikat. Wenn Windows warnt: „Weitere Informationen“, dann „Trotzdem ausführen“.
- Linux: `Exalith_0.1.22_amd64.AppImage` (ausführbar machen und starten) oder `Exalith_0.1.22_amd64.deb` für Debian und Ubuntu.

**Neu**
- Mindestpreis: Gibt es nichts Gleichwertiges, sucht Exalith etwas Schwächeres und zeigt „mind. 40“ statt „Keine Aussage“. Dein Item kann mehr wert sein. Fang beim Verkaufen höher an.

**Behoben**
- Wertvolle Zeilen wie zusätzliche Projektile, % maximales Leben oder Feuer-, Kälte- und Blitzschaden zu Angriffen zählten beim Preis nicht mit. Ein Zauberstab stand deshalb bei 0,5 statt bei rund 20 Erhabenen.
- Eigenschaften mit einer festen Zahl im Text, vor allem auf einzigartigen Items, fehlten in der Handelssuche.
- Einzigartige Items mit besonders hohen Werten wurden zu billig geschätzt. Jetzt zählen nur welche mit ähnlich hohen Werten.
- War eine Suche der Handelsseite zu groß, etwa bei Amuletten mit vielen Zeilen, gab es keinen Preis. Jetzt sucht Exalith mit weniger Zeilen weiter.
- Gab es nur Schwächeres zu kaufen, lag der Preis oft unter dem, was das Schwächere kostet.

### English

**Download**
- Exalith tells you about the new version: choose “Update and restart”.
- Windows: `Exalith_0.1.22_x64-setup.exe`. The installer has no Windows certificate. If Windows warns you, choose “More info”, then “Run anyway”.
- Linux: `Exalith_0.1.22_amd64.AppImage` (make it executable and start it) or `Exalith_0.1.22_amd64.deb` for Debian and Ubuntu.

**New**
- Minimum price: if nothing equal is listed, Exalith looks for something weaker and shows “min. 40” instead of “Can't tell”. Your item may be worth more. Start higher when you sell it.

**Fixed**
- Valuable lines such as additional projectiles, % maximum life or fire, cold and lightning damage to attacks did not count towards the price. A wand was priced at 0.5 instead of about 20 exalted because of this.
- Modifiers with a fixed number in their text, mostly on unique items, were missing from the trade search.
- Unique items with very high rolls were priced too low. Now only those with similarly high rolls count.
- If a search was too big for the trade site, for example amulets with many lines, there was no price. Now Exalith goes on with fewer lines.
- If only weaker items were listed, the price was often below what those weaker items cost.

## 0.1.21 (Beta)

### Deutsch

**Herunterladen**
- Exalith meldet die neue Version selbst: auf „Aktualisieren und neu starten“ klicken.
- Windows: `Exalith_0.1.21_x64-setup.exe`. Der Installer hat kein Windows-Zertifikat. Wenn Windows warnt: „Weitere Informationen“, dann „Trotzdem ausführen“.
- Linux: `Exalith_0.1.21_amd64.AppImage` (ausführbar machen und starten) oder `Exalith_0.1.21_amd64.deb` für Debian und Ubuntu.

**Behoben**
- Seltene Items, bei denen jede Zeile wertvoll ist, bekamen oft keinen Preis: Die gelockerte zweite Suche fiel weg. Jetzt läuft sie.
- Viele gleiche Angebote eines einzigen Verkäufers beenden die Suche nicht mehr zu früh.
- Bremste die Handelsseite bei einer Zusatzsuche, war der schon gefundene Preis weg. Jetzt bleibt er stehen und gilt als grobe Schätzung.
- Die Kiste übernimmt solche halben Preise nicht, sondern fragt noch einmal.
- Kam die fertige Antwort vor der vorläufigen an, stand auf der Karte bis zu 90 Sekunden „wird gerechnet“.
- Zwei schnell hintereinander geänderte Einstellungen überschreiben sich nicht mehr.
- Eine angefangene Eingabe beim Budget verschwindet nicht mehr, wenn du im Spiel das Gebiet wechselst.
- Handelssuche: „tragbar“ richtet sich nach deiner Stufe im Spiel, nicht nach der im Build. Nach einem Sprachwechsel bleiben keine alten Bewertungen stehen.
- Website-Kiste: Volle Kisten mit viel Währung werden vollständig angezeigt. Nach dem Trennen wird nichts mehr gesendet. Eine geleerte Kiste wird auch dann geleert, wenn du dich gleich neu verbindest.

### English

**Download**
- Exalith tells you about the new version: choose “Update and restart”.
- Windows: `Exalith_0.1.21_x64-setup.exe`. The installer has no Windows certificate. If Windows warns you, choose “More info”, then “Run anyway”.
- Linux: `Exalith_0.1.21_amd64.AppImage` (make it executable and start it) or `Exalith_0.1.21_amd64.deb` for Debian and Ubuntu.

**Fixed**
- Rare items on which every modifier is valuable often got no price: the looser second search was skipped. It now runs.
- Many identical offers from a single seller no longer end the search too early.
- If the trade site slowed down an extra search, the price already found was lost. It now stays and counts as a rough estimate.
- The stash does not store such partial prices but asks again.
- If the finished answer arrived before the preliminary one, the card said “calculating” for up to 90 seconds.
- Two settings changed in quick succession no longer overwrite each other.
- A half-typed budget no longer disappears when you change areas in the game.
- Trade search: “wearable” follows your level in the game, not the one in the build. Old ratings no longer stay after switching languages.
- Website stash: full stashes with a lot of currency are shown completely. Nothing is sent after you disconnect. An emptied stash is also emptied if you reconnect right away.

## 0.1.20 (Beta)

### Deutsch

**Herunterladen**
- Exalith meldet die neue Version selbst: auf „Aktualisieren und neu starten“ klicken.
- Windows: `Exalith_0.1.20_x64-setup.exe`. Der Installer hat kein Windows-Zertifikat. Wenn Windows warnt: „Weitere Informationen“, dann „Trotzdem ausführen“.
- Linux: `Exalith_0.1.20_amd64.AppImage` (ausführbar machen und starten) oder `Exalith_0.1.20_amd64.deb` für Debian und Ubuntu.

**Neu**
- Items mit gebrochener Zeile bewertet Exalith jetzt auch als Basis zum Basteln: Was kostet dieselbe Basis mit derselben gebrochenen Zeile? Es zählt, was mehr bringt.

**Behoben**
- Gute Ausrüstung für niedrige Stufen wurde viel zu billig geschätzt. Ein starker Hammer ab Stufe 25 galt als fast wertlos, obwohl vergleichbare mehrere Göttliche kosten. Exalith vergleicht Waffen, Rüstung und Schmuck bis Stufe 60 jetzt nur noch mit dem, was man genauso früh tragen kann.
- Ausrüstung mit einer Fassung mehr als üblich wird jetzt mit ebensolcher verglichen.
- Waffen und Rüstung ohne volle Qualität wurden mit zu schwachen Angeboten verglichen. Die Handelsseite rechnet bei allem Unverderbten mit 20 % Qualität, Exalith jetzt auch.
- Unverderbte Ausrüstung wird nicht mehr mit verderbter verglichen, die oft billiger ist. An verderbter zählt jede Fassung.
- Gespiegelte, geheiligte und doppelt verderbte Angebote drücken den Preis normaler Items nicht mehr.
- Gab es kaum Vergleichbares, zählten die billigsten schwächeren Items. Jetzt zählt zuerst, was mindestens ebenso gut ist.
- Ist eine Suche der Handelsseite zu groß, fragt Exalith einfacher nach, statt keinen Preis zu zeigen.
- Linux: drei bekannte Sicherheitslücken in einem fremden Baustein (zbus) sind geschlossen.
- Lange Währungsnamen schneiden die Karte rechts nicht mehr ab.

### English

**Download**
- Exalith tells you about the new version: choose “Update and restart”.
- Windows: `Exalith_0.1.20_x64-setup.exe`. The installer has no Windows certificate. If Windows warns you, choose “More info”, then “Run anyway”.
- Linux: `Exalith_0.1.20_amd64.AppImage` (make it executable and start it) or `Exalith_0.1.20_amd64.deb` for Debian and Ubuntu.

**New**
- Items with a fractured modifier are now also valued as a base for crafting: what does the same base with the same fractured modifier cost? The higher value counts.

**Fixed**
- Good gear for low levels was valued far too low. A strong hammer from level 25 counted as nearly worthless although similar ones cost several Divine Orbs. Exalith now compares weapons, armour and jewellery up to level 60 only with what you can wear just as early.
- Gear with one socket more than usual is now compared with gear that has it too.
- Weapons and armour without full quality were compared with offers that were too weak. The trade site counts everything uncorrupted with 20% quality, and Exalith now does the same.
- Uncorrupted gear is no longer compared with corrupted gear, which is often cheaper. On corrupted gear every socket counts.
- Mirrored, sanctified and twice corrupted offers no longer pull down the price of normal items.
- With hardly anything similar listed, the cheapest weaker items set the price. Now items at least as good come first.
- If a search is too complex for the trade site, Exalith asks more simply instead of showing no price.
- Linux: three known security issues in a third-party component (zbus) are closed.
- Long currency names no longer cut off the right side of the card.

## 0.1.19 (Beta)

### Deutsch

**Herunterladen**
- Exalith meldet die neue Version selbst: auf „Aktualisieren und neu starten“ klicken.
- Windows: `Exalith_0.1.19_x64-setup.exe`. Der Installer hat kein Windows-Zertifikat. Wenn Windows warnt: „Weitere Informationen“, dann „Trotzdem ausführen“.
- Linux: `Exalith_0.1.19_amd64.AppImage` (ausführbar machen und starten) oder `Exalith_0.1.19_amd64.deb` für Debian und Ubuntu.

**Behoben**
- Neue und umbenannte Items werden im deutschen Spiel wieder erkannt, zum Beispiel Goldformer, Träumerei, Pfortenbrecher, Zalatls Zorn und Der Straßenkrieger. Vorher stand dort „Die Handelsseite kennt dieses Item nicht“.

### English

**Download**
- Exalith tells you about the new version: choose “Update and restart”.
- Windows: `Exalith_0.1.19_x64-setup.exe`. The installer has no Windows certificate. If Windows warns you, choose “More info”, then “Run anyway”.
- Linux: `Exalith_0.1.19_amd64.AppImage` (make it executable and start it) or `Exalith_0.1.19_amd64.deb` for Debian and Ubuntu.

**Fixed**
- New and renamed items are recognised again in the German game client, for example Goldshaper, Reverie, Gatecrasher, Zalatl's Ire and The Road Warrior. Before, Exalith said “The trade site doesn't know this item”.

## 0.1.18 (Beta)

### Deutsch

**Herunterladen**
- Exalith meldet die neue Version selbst: auf „Aktualisieren und neu starten“ klicken.
- Windows: `Exalith_0.1.18_x64-setup.exe`. Der Installer hat kein Windows-Zertifikat. Wenn Windows warnt: „Weitere Informationen“, dann „Trotzdem ausführen“.
- Linux: `Exalith_0.1.18_amd64.AppImage` (ausführbar machen und starten) oder `Exalith_0.1.18_amd64.deb` für Debian und Ubuntu.

**Neu**
- Unter dem Preis steht jetzt auch, was er in den kleineren Währungen macht, zum Beispiel „= 16 Chaos oder 384 Exalted“. Gerechnet wird mit dem aktuellen Kurs der Währungsbörse.
- Auf der Website gibt es den [Preisverlauf](https://exalith.sven-neurath.de/prices/) für Währung, Omen, Essenzen, Runen und Gemmen seit Ligastart.

**Behoben**
- Die Handelssuche nach einer Salbung findet jetzt Amulette.

### English

**Download**
- Exalith tells you about the new version: choose “Update and restart”.
- Windows: `Exalith_0.1.18_x64-setup.exe`. The installer has no Windows certificate. If Windows warns you, choose “More info”, then “Run anyway”.
- Linux: `Exalith_0.1.18_amd64.AppImage` (make it executable and start it) or `Exalith_0.1.18_amd64.deb` for Debian and Ubuntu.

**New**
- Below the price you now see what it is in the smaller currencies, for example “= 16 Chaos or 384 Exalted”, at the current rate of the currency exchange.
- The website now has the [price history](https://exalith.sven-neurath.de/en/prices/) of currency, omens, essences, runes and gems since the start of the league.

**Fixed**
- Searching the trade site for an anointment now finds amulets.

## 0.1.17 (Beta)

### Deutsch

**Herunterladen**
- Exalith meldet die neue Version selbst: auf „Aktualisieren und neu starten“ klicken.
- Windows: `Exalith_0.1.17_x64-setup.exe`. Der Installer hat kein Windows-Zertifikat. Wenn Windows warnt: „Weitere Informationen“, dann „Trotzdem ausführen“.
- Linux: `Exalith_0.1.17_amd64.AppImage` (ausführbar machen und starten) oder `Exalith_0.1.17_amd64.deb` für Debian und Ubuntu.

**Behoben**
- Berater und Planer bleiben nicht mehr bei „rechnet“ stehen, wenn die Rechnung mit einem Build abbricht. Sie melden jetzt den Fehler.
- Der Planer findet jetzt auch Waffen mit nur einer starken Zeile, wenn sonst nichts ins Budget passt.
- Duellant, Schatten und ihre Aszendenzen heißen in der App deutsch.
- Ein einzelner Fehlkauf im Tausch von Chaos gegen Erhabene verzerrt die Kurse nicht mehr.
- Wechselst du direkt nach dem Tastendruck das Fenster, schickt Exalith dort kein Strg+C mehr hin.
- Verbindung zum Konto: Speichern zwei Vorgänge zugleich, geht die Datei nicht mehr kaputt.
- Kiste: Merkst du ein Item und stellst es danach zum Verkauf ein, erkennt Exalith das Angebot.
- Guides mit sehr langem Text laden schnell.

### English

**Download**
- Exalith tells you about the new version: choose “Update and restart”.
- Windows: `Exalith_0.1.17_x64-setup.exe`. The installer has no Windows certificate. If Windows warns you, choose “More info”, then “Run anyway”.
- Linux: `Exalith_0.1.17_amd64.AppImage` (make it executable and start it) or `Exalith_0.1.17_amd64.deb` for Debian and Ubuntu.

**Fixed**
- Advisor and planner no longer stay stuck on “calculating” when the calculation fails for a build. They now show the error.
- The planner now also finds weapons with just one strong modifier when nothing else fits the budget.
- Duelist, Shadow and their ascendancies have their German names in the app.
- A single bad Chaos-for-Exalted trade no longer distorts the rates.
- If you switch windows right after pressing the key, Exalith no longer sends Ctrl+C there.
- Account connection: two saves at the same time no longer damage the file.
- Stash: if you keep an item and list it for sale later, Exalith recognises the offer.
- Guides with very long texts load quickly.

## 0.1.16 (Beta)

### Deutsch

**Herunterladen**
- Exalith meldet die neue Version selbst: auf „Aktualisieren und neu starten“ klicken.
- Windows: `Exalith_0.1.16_x64-setup.exe`. Der Installer hat kein Windows-Zertifikat. Wenn Windows warnt: „Weitere Informationen“, dann „Trotzdem ausführen“.
- Linux: `Exalith_0.1.16_amd64.AppImage` (ausführbar machen und starten) oder `Exalith_0.1.16_amd64.deb` für Debian und Ubuntu.

**Neu**
- Lootfilter: Schalter „Währung und Gemmen immer zeigen“. Was unter deiner Grenze liegt, bleibt dann sichtbar, nur unauffälliger und ohne Ton.

### English

**Download**
- Exalith tells you about the new version: choose “Update and restart”.
- Windows: `Exalith_0.1.16_x64-setup.exe`. The installer has no Windows certificate. If Windows warns you, choose “More info”, then “Run anyway”.
- Linux: `Exalith_0.1.16_amd64.AppImage` (make it executable and start it) or `Exalith_0.1.16_amd64.deb` for Debian and Ubuntu.

**New**
- Loot filter: a switch to always show currency and gems. Anything below your limit then stays visible, just less prominent and without a sound.

## 0.1.15 (Beta)

### Deutsch

**Herunterladen**
- Exalith meldet die neue Version selbst: auf „Aktualisieren und neu starten“ klicken.
- Windows: `Exalith_0.1.15_x64-setup.exe`. Der Installer hat kein Windows-Zertifikat. Wenn Windows warnt: „Weitere Informationen“, dann „Trotzdem ausführen“.
- Linux: `Exalith_0.1.15_amd64.AppImage` (ausführbar machen und starten) oder `Exalith_0.1.15_amd64.deb` für Debian und Ubuntu.

**Neu**
- Lootfilter: eigene Liste. Tipp einen Namen ein, auf Deutsch oder Englisch, und wähle „immer“ oder „nie“.
- Lootfilter: Ton für die besten Funde aussuchen, auch eine eigene MP3- oder WAV-Datei, und alle Töne leiser stellen.
- Lootfilter: Einstellung zum Leveln. In den Akten hebt der Filter Waffen und Rüstung für deinen Build hervor.
- Lootfilter: Auf Wunsch zeigt er Teile mit Qualität oder mehreren Fassungen zum Zerlegen.
- Lootfilter: Eigene Regeln in „Exalith-eigene.filter“ bleiben erhalten, wenn Exalith den Filter neu schreibt.

**Behoben**
- Lootfilter: Exalith holt bei jedem Schreiben die aktuelle Fassung von NeverSink. Nach einem Patch kann ein veralteter Name sonst dafür sorgen, dass das Spiel den Filter nicht lädt.
- Lootfilter: Ungeschliffene Gemmen bis Stufe 16 verschwinden in Karten.

### English

**Download**
- Exalith tells you about the new version: choose “Update and restart”.
- Windows: `Exalith_0.1.15_x64-setup.exe`. The installer has no Windows certificate. If Windows warns you, choose “More info”, then “Run anyway”.
- Linux: `Exalith_0.1.15_amd64.AppImage` (make it executable and start it) or `Exalith_0.1.15_amd64.deb` for Debian and Ubuntu.

**New**
- Loot filter: your own list. Type a name and choose “always” or “never”.
- Loot filter: pick the sound for the best drops, including your own MP3 or WAV file, and turn all sounds down.
- Loot filter: a setting for levelling. In the campaign the filter highlights weapons and armour for your build.
- Loot filter: it can show items with quality or several sockets to salvage.
- Loot filter: your own rules in “Exalith-eigene.filter” are kept when Exalith rewrites the filter.

**Fixed**
- Loot filter: Exalith gets NeverSink's current version every time it writes the filter. Otherwise an outdated name could keep the game from loading the filter after a patch.
- Loot filter: uncut gems up to level 16 disappear in maps.

## 0.1.14 (Beta)

### Deutsch

**Herunterladen**
- Exalith meldet die neue Version selbst: auf „Aktualisieren und neu starten“ klicken.
- Windows: `Exalith_0.1.14_x64-setup.exe`. Der Installer hat kein Windows-Zertifikat. Wenn Windows warnt: „Weitere Informationen“, dann „Trotzdem ausführen“.
- Linux: `Exalith_0.1.14_amd64.AppImage` (ausführbar machen und starten) oder `Exalith_0.1.14_amd64.deb` für Debian und Ubuntu.

**Neu**
- Lootfilter: Exalith baut dir einen Filter mit den aktuellen Kursen der Währungsbörse und legt ihn direkt ins Spiel. Du wählst, ab welchem Preis etwas angezeigt wird. Göttliche und der Spiegel leuchten pink, seltene Waffen und Rüstung für deinen Build hellblau. Solange Exalith läuft, hält es die Kurse aktuell. Die Grundlage ist der freie Filter von NeverSink.

**Behoben**
- Ein einzelner überteuerter Kauf an der Währungsbörse bestimmt nicht mehr den Preis. Die Hoheitliche Scherbe stand deshalb mit 70 Exalted in der Kiste. Wird etwas kaum gehandelt, steht dort lieber kein Preis.

### English

**Download**
- Exalith tells you about the new version: choose “Update and restart”.
- Windows: `Exalith_0.1.14_x64-setup.exe`. The installer has no Windows certificate. If Windows warns you, choose “More info”, then “Run anyway”.
- Linux: `Exalith_0.1.14_amd64.AppImage` (make it executable and start it) or `Exalith_0.1.14_amd64.deb` for Debian and Ubuntu.

**New**
- Loot filter: Exalith builds you a filter from current currency exchange rates and puts it straight in the game. You choose the price from which things are shown. Divine Orbs and the Mirror glow pink, rare weapons and armour for your build bright blue. While Exalith is running, it keeps the rates up to date. It is based on NeverSink's free filter.

**Fixed**
- A single overpriced purchase on the currency exchange no longer sets the price. Because of this a Regal Shard showed up at 70 Exalted. If something is hardly traded, there is no price instead of a wrong one.

## 0.1.13 (Beta)

### Deutsch

**Herunterladen**
- Exalith meldet die neue Version selbst: auf „Aktualisieren und neu starten“ klicken.
- Windows: `Exalith_0.1.13_x64-setup.exe`. Der Installer hat kein Windows-Zertifikat. Wenn Windows warnt: „Weitere Informationen“, dann „Trotzdem ausführen“.
- Linux: `Exalith_0.1.13_amd64.AppImage` (ausführbar machen und starten) oder `Exalith_0.1.13_amd64.deb` für Debian und Ubuntu.

**Neu**
- Das Budget für Upgrades geht jetzt auch in Exalted.
- Beim ersten Start nimmt Exalith die Sprache deines Systems und erklärt, woher es deinen Build bekommt.
- F4 sagt jetzt „Das trägst du schon“, nennt fehlende oder zusätzliche Phiolenplätze und zeigt, was es an einem neuen Item nicht einrechnen kann.

**Behoben**
- **Fairer Vergleich (F4 und Upgrades):** Dein getragenes Teil wird jetzt auch mit 20 % Qualität gerechnet. Leere Fassungen und Amulette rechnet Exalith mit deinen jetzigen Runen und deiner Salbung.
- **Preise:** Ein paar Lockangebote für 1 oder 2 Exalted drücken den Preis nicht mehr.
- **Upgrades:** Gürtel werden wieder gefunden. Vorschläge, die mehr als 5 % Schaden oder Überleben kosten, gibt es nicht mehr.
- Der größte Nachteil steht jetzt zuerst, auch verlorener Wille.
- 85 deutsche Namen von Ausrüstung wurden nicht erkannt, darunter Khanda und Claymore. Gleich benannte Waffen wie „Verziertes Langschwert“ werden jetzt unterschieden.
- **Kiste:** Währung wird je Liga getrennt gezählt. Vorher konnte F7 in einer anderen Liga Mengen löschen.
- **Kiste:** Ein Preis für die alte Menge gilt nicht mehr für die neue. Klappt das Speichern nicht, sagt Exalith das.
- F4 und F7 lassen kopierte Dateien und formatierten Text in der Zwischenablage.
- Ein Fehler beim Rechnen legt F4 nicht mehr lahm.

### English

**Download**
- Exalith tells you about the new version: choose “Update and restart”.
- Windows: `Exalith_0.1.13_x64-setup.exe`. The installer has no Windows certificate. If Windows warns you, choose “More info”, then “Run anyway”.
- Linux: `Exalith_0.1.13_amd64.AppImage` (make it executable and start it) or `Exalith_0.1.13_amd64.deb` for Debian and Ubuntu.

**New**
- You can now set the upgrade budget in Exalted, too.
- On first start Exalith uses your system language and explains where it gets your build from.
- F4 now says “You are already wearing this”, names lost or extra charm slots and shows what it can't calculate on a new item.

**Fixed**
- **Fair comparison (F4 and upgrades):** the item you wear is now calculated with 20% quality as well. Empty sockets and amulets are counted with your current runes and anointment.
- **Prices:** a few bait offers for 1 or 2 Exalted no longer pull the price down.
- **Upgrades:** belts are found again. Suggestions that cost more than 5% damage or survivability are gone.
- The biggest drawback now comes first, including lost Spirit.
- 85 German equipment names were not recognised. Weapons that share a German name are now told apart.
- **Stash:** currency is counted per league. Before, F7 in another league could delete amounts.
- **Stash:** a price for the old amount no longer applies to the new one. Exalith tells you if saving fails.
- F4 and F7 keep copied files and formatted text in your clipboard.
- An error during a calculation no longer disables F4.

## 0.1.12 (Beta)

### Deutsch

**Herunterladen**
- Exalith meldet die neue Version selbst: auf „Aktualisieren und neu starten“ klicken.
- Windows: `Exalith_0.1.12_x64-setup.exe`. Der Installer hat kein Windows-Zertifikat. Wenn Windows warnt: „Weitere Informationen“, dann „Trotzdem ausführen“.
- Linux: `Exalith_0.1.12_amd64.AppImage` (ausführbar machen und starten) oder `Exalith_0.1.12_amd64.deb` für Debian und Ubuntu.

**Neu**
- **Währungstruhe auf einmal einlesen (F7):** Währungstruhe öffnen, Maus neben die Truhe, F7 drücken. Exalith liest alle Mengen der festen Plätze ab und legt sie in deine Kiste. Beim nächsten Mal werden die Mengen aktualisiert.
- Dafür macht Exalith ein Bild vom Spielfenster, wertet es auf deinem Rechner aus und verwirft es sofort. In den Einstellungen lässt sich das abschalten.
- Die freien Plätze unten in der Truhe und andere Fächer liest es noch nicht, dort weiter F7 auf das einzelne Item. Unter Windows muss das Spiel im Fenster oder im randlosen Fenster laufen.

### English

**Download**
- Exalith tells you about the new version: choose “Update and restart”.
- Windows: `Exalith_0.1.12_x64-setup.exe`. The installer has no Windows certificate. If Windows warns you, choose “More info”, then “Run anyway”.
- Linux: `Exalith_0.1.12_amd64.AppImage` (make it executable and start it) or `Exalith_0.1.12_amd64.deb` for Debian and Ubuntu.

**New**
- **Read the whole currency tab at once (F7):** open the currency tab, move the mouse next to the stash and press F7. Exalith reads all amounts in the fixed slots and puts them in your stash. Next time it updates the amounts.
- To do this Exalith takes a picture of the game window, reads it on your computer and discards it right away. You can turn this off in the settings.
- It doesn't read the free slots at the bottom of the tab or other tabs yet; press F7 on the single item there. On Windows the game has to run in a window or a borderless window.

## 0.1.11 (Beta)

### Deutsch

**Herunterladen**
- Exalith meldet die neue Version selbst: auf „Aktualisieren und neu starten“ klicken.
- Windows: `Exalith_0.1.11_x64-setup.exe`. Der Installer hat kein Windows-Zertifikat. Wenn Windows warnt: „Weitere Informationen“, dann „Trotzdem ausführen“.
- Linux: `Exalith_0.1.11_amd64.AppImage` (ausführbar machen und starten) oder `Exalith_0.1.11_amd64.deb` für Debian und Ubuntu.

**Neu**
- **Angebote direkt im Preisfenster (F4):** Unter dem Preis stehen die fünf billigsten vergleichbaren Angebote, mit Preis, Ähnlichkeit und wie lange sie schon drinstehen. Das sind Angebote, keine bestätigten Verkäufe.

### English

**Download**
- Exalith tells you about the new version: choose “Update and restart”.
- Windows: `Exalith_0.1.11_x64-setup.exe`. The installer has no Windows certificate. If Windows warns you, choose “More info”, then “Run anyway”.
- Linux: `Exalith_0.1.11_amd64.AppImage` (make it executable and start it) or `Exalith_0.1.11_amd64.deb` for Debian and Ubuntu.

**New**
- **Offers right in the price window (F4):** Below the price you see the five cheapest comparable offers with price, similarity and how long they have been listed. These are asking prices, not confirmed sales.

## 0.1.10 (Beta)

### Deutsch

**Herunterladen**
- Exalith meldet die neue Version selbst: auf „Aktualisieren und neu starten“ klicken.
- Windows: `Exalith_0.1.10_x64-setup.exe`. Der Installer hat kein Windows-Zertifikat. Wenn Windows warnt: „Weitere Informationen“, dann „Trotzdem ausführen“.
- Linux: `Exalith_0.1.10_amd64.AppImage` (ausführbar machen und starten) oder `Exalith_0.1.10_amd64.deb` für Debian und Ubuntu.

**Neu**
- **Neues Preisfenster (F4):** Oben steht das Bild des Items, daneben groß der Preis mit dem Symbol der Währung.
- **Angebote ansehen:** Ein Klick im Preisfenster öffnet die passende Suche auf der Handelsseite. Du siehst auch, aus wie vielen Angeboten der Preis kommt.

**Behoben**
- **Öfter ein Preis für seltene Ausrüstung:** Gibt es kein Item mit ähnlichen Zeilen, vergleicht Exalith jetzt Schaden, Verteidigung, Leben und Widerstände in der Summe.

### English

**Download**
- Exalith tells you about the new version: choose “Update and restart”.
- Windows: `Exalith_0.1.10_x64-setup.exe`. The installer has no Windows certificate. If Windows warns you, choose “More info”, then “Run anyway”.
- Linux: `Exalith_0.1.10_amd64.AppImage` (make it executable and start it) or `Exalith_0.1.10_amd64.deb` for Debian and Ubuntu.

**New**
- **New price window (F4):** The item's picture is at the top, next to a large price with the currency symbol.
- **View offers:** One click in the price window opens the matching search on the trade site. You also see how many offers the price is based on.

**Fixed**
- **Prices for more rare gear:** If no item has similar lines, Exalith now compares total damage, defences, life and resistances.

## 0.1.9 (Beta)

### Deutsch

**Herunterladen**
- Exalith meldet die neue Version selbst: auf „Aktualisieren und neu starten“ klicken.
- Windows: `Exalith_0.1.9_x64-setup.exe`. Der Installer hat kein Windows-Zertifikat. Wenn Windows warnt: „Weitere Informationen“, dann „Trotzdem ausführen“.
- Linux: `Exalith_0.1.9_amd64.AppImage` (ausführbar machen und starten) oder `Exalith_0.1.9_amd64.deb` für Debian und Ubuntu.

**Neu**
- **Atlas-Bäume wie im Spiel:** Die sieben Bäume haben jetzt Symbole, Rahmen und Hintergrund von GGG. Blau leuchtet, was du hast. Die Zahlen zeigen, was sich als Nächstes lohnt.
- **Der ganze Baum in der App:** Im Reiter „Atlas“ siehst du die Karte und hakst direkt darauf ab. Der Berater im Spiel zeigt das Symbol zu jedem Schritt.
- **Atlas in der App:** Der Berater (F6) hat oben jetzt „Build“ und „Atlas“. Du siehst für alle sieben Atlas-Bäume den nächsten Punkt und hakst ab, was du hast.
- **Berater verschieben:** Oben anfassen und ziehen. Unten am Griff änderst du die Höhe. Exalith merkt sich beides, ein Doppelklick oben setzt es zurück.
- **Hinweis auf alte Builds:** Der Berater zeigt, wann dein Build geladen wurde, und fragt nach 12 Stunden, ob deine Ausrüstung noch stimmt.
- **Schneller:** Start und Ratschläge rechnen auf mehreren Prozessorkernen.

**Behoben**
- **Kein Rat mehr, der dich umbringt:** Fertigkeiten wie Vaal-Pakt, mit denen Fläschchen und Regeneration kein Leben mehr geben, werden nicht mehr als nächster Schritt empfohlen.
- **× bleibt erreichbar:** Kopf und Schließen-Knopf des Beraters bleiben beim Scrollen stehen.

### English

**Download**
- Exalith tells you about the new version: choose “Update and restart”.
- Windows: `Exalith_0.1.9_x64-setup.exe`. The installer has no Windows certificate. If Windows warns you, choose “More info”, then “Run anyway”.
- Linux: `Exalith_0.1.9_amd64.AppImage` (make it executable and start it) or `Exalith_0.1.9_amd64.deb` for Debian and Ubuntu.

**New**
- **Atlas trees like in the game:** all seven trees now have GGG's icons, frames and background. What you have glows blue. The numbers show what is worth taking next.
- **The whole tree in the app:** the “Atlas” tab shows the map, and you tick points off right on it. The advisor in the game shows the icon for each step.
- **The atlas in the app:** the advisor (F6) now has “Build” and “Atlas” at the top. It shows the next point for all seven atlas trees, and you tick off what you have.
- **Move the advisor:** grab it at the top and drag. The handle at the bottom changes its height. Exalith remembers both, a double-click at the top resets them.
- **A note on old builds:** the advisor shows when your build was loaded, and after 12 hours asks whether your gear still matches.
- **Faster:** starting up and working out advice now use several processor cores.

**Fixed**
- **No more advice that gets you killed:** passives like Vaal Pact, which stop flasks and regeneration from restoring life, are no longer suggested as the next step.
- **× stays within reach:** the advisor's header and close button stay in place while you scroll.

## 0.1.7 (Beta)

### Deutsch

**Herunterladen**
- Exalith meldet die neue Version selbst: auf „Aktualisieren und neu starten“ klicken.
- Windows: `Exalith_0.1.7_x64-setup.exe`. Der Installer hat kein Windows-Zertifikat. Wenn Windows warnt: „Weitere Informationen“, dann „Trotzdem ausführen“.
- Linux: `Exalith_0.1.7_amd64.AppImage` (ausführbar machen und starten) oder `Exalith_0.1.7_amd64.deb` für Debian und Ubuntu.

**Neu**
- **Tasten auf der Startseite:** F4, F6 und F7 stehen jetzt direkt dort. Ist eine Taste schon von einem anderen Programm belegt, siehst du eine Warnung.
- **Berater ohne Build:** F6 zeigt jetzt einen Knopf, mit dem du deinen Build gleich laden kannst.

**Behoben**
- **Außergewöhnliche Items werden erkannt:** Bei „Außergewöhnliche Kalguur-Stulpen“ stand bisher „Keine Ausrüstung“ und „Die Handelsseite antwortet nicht“.
- **Genauere Preise:** Exalith vergleicht jetzt auch die Gesamtstärke eines Items. Mittelmäßige Items wurden bisher teils viel zu hoch geschätzt.
- **Das Beraterfenster springt nicht mehr:** Es bleibt oben an seinem Platz.
- **Klarere Meldungen**, wenn die Handelsseite ein Item nicht kennt oder die Wechselkurse fehlen.

### English

**Download**
- Exalith tells you about the new version: choose “Update and restart”.
- Windows: `Exalith_0.1.7_x64-setup.exe`. The installer has no Windows certificate. If Windows warns you, choose “More info”, then “Run anyway”.
- Linux: `Exalith_0.1.7_amd64.AppImage` (make it executable and start it) or `Exalith_0.1.7_amd64.deb` for Debian and Ubuntu.

**New**
- **Hotkeys on the start page:** F4, F6 and F7 are now shown right there. If another program already uses one of them, you get a warning.
- **Advisor without a build:** F6 now shows a button to load your build right away.

**Fixed**
- **Exceptional items are recognised:** “Exceptional Kalguuran Cuffs” copied from a German client used to say “Not equipment” and “The trade site isn't answering”.
- **More accurate prices:** Exalith now also compares the overall strength of an item. Mediocre items were sometimes valued far too high.
- **The advisor window no longer jumps:** it stays in place at the top.
- **Clearer messages** when the trade site doesn't know an item or exchange rates are missing.

## 0.1.6 (Beta)

### Deutsch

**Herunterladen**
- Exalith meldet die neue Version selbst: auf „Aktualisieren und neu starten“ klicken.
- Windows: `Exalith_0.1.6_x64-setup.exe`. Der Installer hat kein Windows-Zertifikat. Wenn Windows warnt: „Weitere Informationen“, dann „Trotzdem ausführen“.
- Linux: `Exalith_0.1.6_amd64.AppImage` (ausführbar machen und starten) oder `Exalith_0.1.6_amd64.deb` für Debian und Ubuntu.

**Behoben**
- **„Zum Angebot“ führt jetzt zum richtigen Item:** Bisher öffnete der Knopf die ganze Suche, und man musste das Item selbst finden. Ist es schon verkauft, sagt der Knopf das.
- **Warnung vor versteckten Verlusten:** Manche Effekte einzigartiger Items rechnet Path of Building nicht mit, etwa die Heilung vor jedem Treffer auf „Dem Schicksal zum Trotz“. Würdest du so ein Item ersetzen, steht jetzt „Vorsicht“ mit dem Effekt dabei.
- **Bedingungen werden genannt:** Zählt eine Eigenschaft nur unter einer Bedingung, etwa gegen Gegner mit zerbrochener Rüstung, sagt F4 das, statt nur „Bringt deinem Build nichts“.
- **Juwelen haben öfter einen Preis:** Exalith vergleicht sie jetzt nach ihren eigenen Eigenschaften.

### English

**Download**
- Exalith tells you about the new version: choose “Update and restart”.
- Windows: `Exalith_0.1.6_x64-setup.exe`. The installer has no Windows certificate. If Windows warns you, choose “More info”, then “Run anyway”.
- Linux: `Exalith_0.1.6_amd64.AppImage` (make it executable and start it) or `Exalith_0.1.6_amd64.deb` for Debian and Ubuntu.

**Fixed**
- **“View offer” now leads to the right item:** the button used to open the whole search and left you to find the item. If it has been sold, the button says so.
- **A warning about hidden losses:** Path of Building leaves some effects of unique items out of its numbers, such as the recovery before every hit on “Defiance of Destiny”. If you would replace such an item, Exalith now says “Careful” and names the effect.
- **Conditions are named:** if a modifier only counts under a condition, such as against enemies with broken armour, F4 says so instead of just “Does nothing for your build”.
- **Jewels have a price more often:** Exalith now compares them by their own modifiers.

## 0.1.5 (Beta)

### Deutsch

**Herunterladen**
- Exalith meldet die neue Version selbst: auf „Aktualisieren und neu starten“ klicken.
- Windows: `Exalith_0.1.5_x64-setup.exe`. Der Installer hat kein Windows-Zertifikat. Wenn Windows warnt: „Weitere Informationen“, dann „Trotzdem ausführen“.
- Linux: `Exalith_0.1.5_amd64.AppImage` (ausführbar machen und starten) oder `Exalith_0.1.5_amd64.deb` für Debian und Ubuntu.

**Neu**
- **„Kauf das hier“ im Spiel:** F6 sucht auf Knopfdruck Upgrades für deinen Build und zeigt die drei besten mit Preis, Gewinn und Knopf zum Angebot.
- **„Verkauf das hier“:** Exalith sagt dir, was aus deiner Kiste weg kann, zu welchem Preis, und wann du ihn senken solltest.
- **Währung, Runen und Essenzen haben jetzt einen Wert:** F4 und die Kiste zeigen Menge und Kurs der Währungsbörse. Noch einmal F7 auf denselben Stapel aktualisiert die Menge.
- **Kiste auf der Website:** Karten mit den Grafiken aus dem Spiel, nach Ausrüstung, Währung und Runen sortiert.

**Behoben**
- **Attribute stimmen:** Was ein Item selbst an Stärke, Geschick oder Intelligenz gibt, zählt nicht mehr für seine eigene Anforderung. Exalith warnt auch, wenn nach dem Tausch ein anderes Item nicht mehr tragbar wäre, und der Planer schlägt so etwas nicht mehr vor.
- **Ehrlichere Preise:** Gibt es ebenso gute Items billiger, zieht ein einzelner Wunschpreis die Schätzung nicht mehr hoch. Ist der obere Preis nur geraten, steht dort „unklar“.
- Der Berater empfiehlt keine Boni mehr, die ohne Mana nicht wirken.
- **Tafeln haben jetzt einen Preis:** Mit deutschem Spiel fand Exalith für sie keine Angebote. Der Hinweis auf Path of Building ist dort weg.

### English

**Download**
- Exalith tells you about the new version: choose “Update and restart”.
- Windows: `Exalith_0.1.5_x64-setup.exe`. The installer has no Windows certificate. If Windows warns you, choose “More info”, then “Run anyway”.
- Linux: `Exalith_0.1.5_amd64.AppImage` (make it executable and start it) or `Exalith_0.1.5_amd64.deb` for Debian and Ubuntu.

**New**
- **“Buy this” in the game:** at the press of a button, F6 finds upgrades for your build and shows the best three with price, gain and a button to the offer.
- **“Sell this”:** Exalith tells you what can go from your stash, at what price, and when to lower it.
- **Currency, runes and essences now have a value:** F4 and the stash show the amount and the currency exchange rate. Press F7 on the same stack again to update the amount.
- **Stash on the website:** cards with the game's item art, grouped into gear, currency and runes.

**Fixed**
- **Attributes are right:** strength, dexterity or intelligence an item gives no longer counts towards its own requirement. Exalith also warns you when another item could no longer be worn after the swap, and the planner no longer suggests such items.
- **More honest prices:** if items just as good are listed for less, a single hopeful price no longer pushes the estimate up. If the upper price is only a guess, it says “unclear”.
- The advisor no longer recommends bonuses that do nothing without mana.
- **Tablets now have a price:** with a German game client, Exalith found no offers for them. The note about Path of Building is gone there.

## 0.1.4 (Beta)

### Deutsch

**Herunterladen**
- Exalith meldet die neue Version selbst: auf „Aktualisieren und neu starten“ klicken.
- Windows: `Exalith_0.1.4_x64-setup.exe`. Der Installer hat kein Windows-Zertifikat. Wenn Windows warnt: „Weitere Informationen“, dann „Trotzdem ausführen“.
- Linux: `Exalith_0.1.4_amd64.AppImage` (ausführbar machen und starten) oder `Exalith_0.1.4_amd64.deb` für Debian und Ubuntu.

**Behoben**
- **F4 kopiert sofort,** auch wenn dein Build noch lädt. Vorher konnte das Kopieren Sekunden zu spät kommen und das falsche Item treffen.
- **Deine Zwischenablage bleibt:** Was vor F4 oder F7 darin lag, Text oder Bild, ist danach wieder da.
- **Liga gewechselt, Kiste weg:** Wer die Liga wechselte, während die eigenen Angebote geladen wurden, konnte Items aus der Kiste verlieren. Das geht nicht mehr.
- **Gesamtwert der Kiste:** Preise von verschiedenen Tagen werden jetzt richtig zusammengezählt.
- **Kein Item doppelt:** Ein auf Deutsch gemerktes Item und dein Angebot dafür sind jetzt ein Eintrag.
- **Zweihandwaffen:** Beim Vergleich steht dabei, wenn auch das Teil in der anderen Hand wegfällt. Der Upgrade-Planer sucht für die zweite Hand nur noch, was dort passt.
- **Ein Item ohne Antwort** hält die übrigen Preise der Kiste nicht mehr auf.
- Guides mit mehreren Dateien wählen die passende Etappe unabhängig von der Reihenfolge. Einstellungen gehen beim Bearbeiten nicht mehr verloren, und die App meldet, wenn eine Taste schon belegt ist.

### English

**Download**
- Exalith tells you about the new version: choose “Update and restart”.
- Windows: `Exalith_0.1.4_x64-setup.exe`. The installer has no Windows certificate. If Windows warns you, choose “More info”, then “Run anyway”.
- Linux: `Exalith_0.1.4_amd64.AppImage` (make it executable and start it) or `Exalith_0.1.4_amd64.deb` for Debian and Ubuntu.

**Fixed**
- **F4 copies at once,** even while your build is loading. Before, the copy could come seconds late and hit the wrong item.
- **Your clipboard stays yours:** whatever was in it before F4 or F7, text or picture, is back afterwards.
- **Switching leagues could empty your stash:** changing the league while your own listings were loading could remove items. It can't any more.
- **Stash total:** prices from different days now add up correctly.
- **No item twice:** an item kept in German and your listing of it are now one entry.
- **Two-handed weapons:** comparisons now say when you also lose what is in the other hand. The upgrade planner only looks for things that fit there.
- **One item without an answer** no longer holds up the other prices in your stash.
- Guides made of several files pick the right stage whatever the order. Settings are no longer lost while you edit them, and the app tells you when a key is already taken.

## 0.1.3 (Beta)

### Deutsch

**Herunterladen**
- Exalith meldet die neue Version selbst: auf „Aktualisieren und neu starten“ klicken.
- Windows: `Exalith_0.1.3_x64-setup.exe`. Der Installer hat kein Windows-Zertifikat. Wenn Windows warnt: „Weitere Informationen“, dann „Trotzdem ausführen“.
- Linux: `Exalith_0.1.3_amd64.AppImage` (ausführbar machen und starten) oder `Exalith_0.1.3_amd64.deb` für Debian und Ubuntu.

**Neu**
- **Was ist deine Kiste wert?** Zu jedem gemerkten Item holt Exalith nach und nach einen Preis, dazu die Summe. Die Preise bleiben gespeichert: Du siehst, was steigt und was fällt.
- **Deine Angebote auf einmal:** Mit deinem Kontonamen (Name#1234) kommt in die Kiste, was du öffentlich zum Verkauf anbietest. Daneben steht, was du verlangst.
- **Kiste auf der Website:** Wenn du magst, schickt die App deine Kiste in dein Konto. Dort siehst du auch am Handy den Wertverlauf, was steigt und was weg kann. Nur du siehst sie.
- **Sicherer gespeichert:** Eine beschädigte Datei wird nie mehr überschrieben, sondern daneben aufgehoben.
- **Schneller merken:** F7 zeigt nur noch ein kleines Häkchen, das schnell wieder verschwindet.

### English

**Download**
- Exalith tells you about the new version: choose “Update and restart”.
- Windows: `Exalith_0.1.3_x64-setup.exe`. The installer has no Windows certificate. If Windows warns you, choose “More info”, then “Run anyway”.
- Linux: `Exalith_0.1.3_amd64.AppImage` (make it executable and start it) or `Exalith_0.1.3_amd64.deb` for Debian and Ubuntu.

**New**
- **What is your stash worth?** Exalith looks up a price for every kept item, one after the other, and adds them up. Prices are saved, so you see what rises and what falls.
- **All your listings at once:** enter your account name (Name#1234) and everything you offer publicly goes into your stash, next to the price you ask.
- **Your stash on the website:** if you like, the app sends your stash to your account. There you see its value over time, what is rising and what can go, on your phone too. Only you can see it.
- **Safer files:** a damaged file is never overwritten any more, it is kept next to the new one.
- **Keep items faster:** F7 now shows just a small tick that goes away quickly.

## 0.1.2 (Beta)

### Deutsch

**Herunterladen**
- Exalith 0.1.1 meldet die neue Version selbst: auf „Aktualisieren und neu starten“ klicken.
- Windows: `Exalith_0.1.2_x64-setup.exe`. Der Installer hat kein Windows-Zertifikat. Wenn Windows warnt: „Weitere Informationen“, dann „Trotzdem ausführen“.
- Linux: `Exalith_0.1.2_amd64.AppImage` (ausführbar machen und starten) oder `Exalith_0.1.2_amd64.deb` für Debian und Ubuntu.

**Neu**
- **Guides folgen:** Zieh eine `.build`-Datei oder ein ZIP mit mehreren Etappen in den neuen Reiter „Guide“. Exalith sagt dir, welche Punkte, Gemmen und Items dir noch fehlen, und legt den Guide auf Wunsch ins Spiel. Auch der Berater (F6) zeigt den nächsten Schritt.
- **Meine Kiste:** Maus über ein Item, F7 drücken, gemerkt. Exalith sagt dir, ab welcher Stufe es in deinen Build gehört.
- **Build direkt aus Path of Building:** Gespeicherte Builds stehen zur Auswahl. Speicherst du dort neu, ist der Build in Exalith sofort aktuell.
- Rechnet mit Path of Building 0.28: „Strahlende Trauer“ und „Schwarzflamme“ zählen jetzt richtig.
- Ist im Build noch ein schwacher Skill ausgewählt, misst Exalith am klar stärkeren. Vorher waren Urteile und Tipps dann falsch.
- Schadenskurve auch für Skills, die ein Item gewährt. Die Lebenskurve stimmt nun bei jedem Build.
- Builds aus älterem Path of Building behalten ihre Quest-Belohnungen.

### English

**Download**
- Exalith 0.1.1 tells you about the new version: choose “Update and restart”.
- Windows: `Exalith_0.1.2_x64-setup.exe`. The installer has no Windows certificate. If Windows warns you, choose “More info”, then “Run anyway”.
- Linux: `Exalith_0.1.2_amd64.AppImage` (make it executable and start it) or `Exalith_0.1.2_amd64.deb` for Debian and Ubuntu.

**New**
- **Follow a guide:** drag a `.build` file, or a ZIP with several stages, into the new “Guide” tab. Exalith tells you which points, gems and items you still need, and can put the guide in the game for you. The advisor (F6) shows the next step, too.
- **My stash:** hover an item, press F7, and it's kept. Exalith tells you from which level it belongs in your build.
- **Builds straight from Path of Building:** pick one of your saved builds. Save it there again and Exalith is up to date at once.
- Calculates with Path of Building 0.28: Radiant Grief and Blackflame now count properly.
- If a build still has a weak skill selected, Exalith measures by the clearly stronger one. Verdicts and advice were wrong in that case.
- Damage curve for skills granted by items, too. The life curve is now right for every build.
- Builds from older versions of Path of Building keep their quest rewards.

## 0.1.1 (Beta)

### Deutsch

**Herunterladen**
- Windows: `Exalith_0.1.1_x64-setup.exe`. Der Installer hat kein Windows-Zertifikat. Wenn Windows warnt: „Weitere Informationen“, dann „Trotzdem ausführen“.
- Linux: `Exalith_0.1.1_amd64.AppImage` (ausführbar machen und starten) oder `Exalith_0.1.1_amd64.deb` für Debian und Ubuntu.

**Neu**
- **Updates in der App:** Exalith sagt beim Start, wenn es eine neue Version gibt, und installiert sie auf Knopfdruck. Abschalten geht in den Einstellungen. Von 0.1.0 auf 0.1.1 musst du noch einmal selbst herunterladen. Das `.deb` aktualisierst du weiter von Hand.
- Einzigartige Items: Der Preis war zu hoch, weil auch Nebenwerte wie Stärke so gut sein mussten wie bei dir. Jetzt zählen nur die Werte, für die Käufer bezahlen.
- Preise stehen in Chaos, wenn der Markt in Chaos handelt. Handelssuche und Planer zeigen den Preis so, wie der Verkäufer ihn eingestellt hat.
- Die Karte zeigt Namen in deiner Sprache.

### English

**Download**
- Windows: `Exalith_0.1.1_x64-setup.exe`. The installer has no Windows certificate. If Windows warns you, choose “More info”, then “Run anyway”.
- Linux: `Exalith_0.1.1_amd64.AppImage` (make it executable and start it) or `Exalith_0.1.1_amd64.deb` for Debian and Ubuntu.

**New**
- **Updates in the app:** Exalith tells you at startup when there is a new version and installs it at the press of a button. You can turn this off in the settings. Going from 0.1.0 to 0.1.1 still takes one manual download. The `.deb` is still updated by hand.
- Unique items: prices were too high because side rolls such as Strength had to be as good as yours. Now only the rolls buyers pay for count.
- Prices are shown in Chaos when the market trades in Chaos. Trade search and planner show the price the way the seller listed it.
- The card shows names in your language.

## 0.1.0 (Beta)

**Exalith ist noch nie im echten Spiel gelaufen.** Diese Beta ist zum Ausprobieren da. [Was hakt, bitte melden](https://github.com/darksoon/exalith/issues).

### Deutsch

**Herunterladen**
- Windows: `Exalith_0.1.0_x64-setup.exe`. Der Installer ist nicht signiert. Wenn Windows warnt: „Weitere Informationen“, dann „Trotzdem ausführen“.
- Linux: `Exalith_0.1.0_amd64.AppImage` (ausführbar machen und starten) oder `Exalith_0.1.0_amd64.deb` für Debian und Ubuntu.

**So geht es los**
1. Path of Exile 2 auf „Fenster ohne Rahmen“ stellen.
2. In Exalith unter „Charakter“ deinen Build einfügen (Path-of-Building-Code oder Link).
3. Im Spiel die Maus auf ein Item oder einen Wegstein halten und **F4** drücken. **F6** öffnet den Berater.

**Das ist drin**
- Urteil zu jedem Item: anziehen, aufpassen, verkaufen oder liegen lassen, mit Preis
- Wegsteine: was in deinem Build gefährlich wird
- Berater, Upgrade-Planer und Handelssuche, alles auf Deutsch und Englisch

**Das wissen wir schon**
- Unter Windows wird Exalith automatisch gebaut und getestet, aber die Oberfläche hat dort noch niemand geöffnet.
- Bei älteren Builds kann der Schaden deutlich von Path of Building abweichen.
- Auf manchen Wayland-Desktops kann die Karte hinter dem Spiel bleiben.
- Preise sind Angebote, keine bestätigten Verkäufe.

### English

**Download**
- Windows: `Exalith_0.1.0_x64-setup.exe`. The installer is not signed. If Windows warns you, choose “More info”, then “Run anyway”.
- Linux: `Exalith_0.1.0_amd64.AppImage` (make it executable and start it) or `Exalith_0.1.0_amd64.deb` for Debian and Ubuntu.

**Getting started**
1. Set Path of Exile 2 to borderless window mode.
2. Paste your build under “Character” in Exalith (Path of Building code or link).
3. In the game, hover an item or a waystone and press **F4**. **F6** opens the advisor.

**What's in it**
- A verdict for every item: wear it, careful, sell it or leave it, with a price
- Waystones: what gets dangerous for your build
- Advisor, upgrade planner and trade search, all in German and English

**What we already know**
- **It has never run in the real game.** On Windows it is built and tested automatically, but nobody has opened the interface there yet.
- With older builds the damage can differ clearly from Path of Building.
- On some Wayland desktops the card may stay behind the game.
- Prices are listings, not confirmed sales.

---

`SHA256SUMS` lists the checksums. The files are built on GitHub from the tagged source code; you can check that with `gh attestation verify <file> -R darksoon/exalith`.

This product isn't affiliated with or endorsed by Grinding Gear Games in any way.
