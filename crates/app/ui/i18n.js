const texts = {
  de: {
    quick: "Schnell weg", patient: "Mit Geduld", rough: "Grob geschätzt, es gibt wenig Vergleichbares.",
    pricing: "Preis wird gesucht …", noPrice: "Kein vergleichbares Angebot gefunden.", replaces: "ersetzt", close: "Schließen",
    upgrades: "Upgrades", market: "Handel", test: "Item prüfen", settings: "Einstellungen",
    noBuild: "Kein Build geladen", level: "Stufe", changeBuild: "Build wechseln",
    buildTitle: "Erst dein Build, dann die Antworten",
    buildHint: "In Path of Building auf „Import/Export“, dann „Generate“ und „Copy“. Hier einfügen. Ein pobb.in-Link geht auch.",
    buildLabel: "Path-of-Building-Code oder Link", load: "Build laden", loading: "Wird geladen …", cancel: "Abbrechen",
    goal: "Was fehlt dir?", damage: "Mehr Schaden", survival: "Mehr aushalten", resistances: "Resistenzen", balanced: "Von allem etwas",
    phase: "Wo spielst du?", campaign: "Akte", maps: "Maps", budget: "Budget pro Teil", budgetUnit: "Divine",
    search: "Upgrades suchen", stop: "Stopp", starting: "Path of Building startet …",
    planHint: "Wir prüfen jeden Platz mit echten Angeboten und rechnen sie in deinem Build durch. Oben steht, was pro Divine am meisten bringt.",
    planSlot: "{slot} wird geprüft ({index} von {total})", planDone: "Fertig. Oben steht das meiste Upgrade fürs Geld.",
    planNone: "Im Budget gibt es gerade kein Upgrade. Versuch es mit mehr Budget oder einem anderen Ziel.",
    planEmpty: "Nichts Besseres im Budget: {slots}.", planStopped: "Angehalten.",
    trade: "Auf der Handelsseite ansehen", mods: "Eigenschaften", careful: "Mit Haken", stale: "Ziel oder Budget geändert. Such noch einmal für neue Vorschläge.",
    testHint: "Im Spiel mit Strg+C kopieren und hier einfügen. Im Spiel selbst reicht die Taste {hotkey}.",
    testLabel: "Kopiertes Item", check: "Prüfen", checking: "Wird geprüft …",
    language: "Sprache", hotkey: "Taste im Spiel", hotkeyHint: "Maus über ein Item, Taste drücken.",
    hotkeyError: "Diese Taste geht nicht. Nimm F1 bis F12 oder eine Kombination mit Strg oder Alt.",
    league: "Liga", leagueNow: "Immer die aktuelle ({league})",
    marketItem: "Item", marketItemHint: "Name oder Basis, Deutsch oder Englisch", marketCategory: "Oder nur die Art", anyCategory: "Alles",
    marketMax: "Höchstens", marketStat: "Muss können", marketStatHint: "z. B. Feuerwiderstand, Leben, Lauftempo", min: "mindestens", remove: "Entfernen",
    marketWearable: "Nur was ich tragen kann", marketGo: "Angebote suchen", marketAgain: "Neu laden", marketMore: "Mehr laden",
    marketHint: "Such nach einem Namen, einer Art oder Eigenschaften. Mit geladenem Build siehst du gleich, was jedes Angebot dir bringt.",
    marketEmpty: "Wähle erst ein Item, eine Art oder eine Eigenschaft.", marketUnknown: "Dieses Item kenne ich nicht. Wähle eins aus der Liste.",
    statUnknown: "Wähle die Eigenschaft aus der Liste oder leere das Feld.",
    marketNone: "Dazu gibt es gerade kein Angebot. Nimm eine Eigenschaft weg oder senke die Werte.",
    marketFound: "{total} Angebote, billigste zuerst.", marketMany: "Mehr als {total} Angebote, billigste zuerst.", marketAge: "Stand: vor {age} Min.",
    marketGone: "Diese Angebote sind gerade weg.", sortBy: "Sortieren", sortPrice: "Preis", sortGain: "Gewinn für mich",
    rateWear: "Upgrade", rateCareful: "Upgrade mit Haken", rateNo: "Kein Upgrade",
    worth: "Verkaufen lohnt sich ab", worthHint: "Billigeres heißt „Liegen lassen“.", save: "Speichern", saved: "Gespeichert.",
  },
  en: {
    quick: "Quick sale", patient: "If you wait", rough: "Rough estimate, few similar items are listed.",
    pricing: "Looking up the price …", noPrice: "No comparable listing found.", replaces: "replaces", close: "Close",
    upgrades: "Upgrades", market: "Trade", test: "Check an item", settings: "Settings",
    noBuild: "No build loaded", level: "Level", changeBuild: "Change build",
    buildTitle: "Your build first, then the answers",
    buildHint: "In Path of Building open “Import/Export”, then “Generate” and “Copy”. Paste it here. A pobb.in link works too.",
    buildLabel: "Path of Building code or link", load: "Load build", loading: "Loading …", cancel: "Cancel",
    goal: "What are you missing?", damage: "More damage", survival: "More toughness", resistances: "Resistances", balanced: "A bit of everything",
    phase: "Where are you playing?", campaign: "Campaign", maps: "Maps", budget: "Budget per item", budgetUnit: "Divine",
    search: "Find upgrades", stop: "Stop", starting: "Starting Path of Building …",
    planHint: "We check every slot with real listings and calculate them in your build. The most gain per Divine comes first.",
    planSlot: "Checking {slot} ({index} of {total})", planDone: "Done. The most upgrade for your money is at the top.",
    planNone: "No upgrade within your budget right now. Try a higher budget or another goal.",
    planEmpty: "Nothing better within budget: {slots}.", planStopped: "Stopped.",
    trade: "View on the trade site", mods: "Modifiers", careful: "With a catch", stale: "Goal or budget changed. Search again for new suggestions.",
    testHint: "Copy with Ctrl+C in the game and paste it here. In the game itself, just press {hotkey}.",
    testLabel: "Copied item", check: "Check", checking: "Checking …",
    language: "Language", hotkey: "Key in the game", hotkeyHint: "Hover an item, press the key.",
    hotkeyError: "This key won’t work. Use F1 to F12 or a combination with Ctrl or Alt.",
    league: "League", leagueNow: "Always the current one ({league})",
    marketItem: "Item", marketItemHint: "Name or base type", marketCategory: "Or just the type", anyCategory: "Anything",
    marketMax: "At most", marketStat: "Must have", marketStatHint: "e.g. fire resistance, life, movement speed", min: "at least", remove: "Remove",
    marketWearable: "Only what I can wear", marketGo: "Find offers", marketAgain: "Reload", marketMore: "Load more",
    marketHint: "Search by name, type or modifiers. With a build loaded you see right away what each offer does for you.",
    marketEmpty: "Pick an item, a type or a modifier first.", marketUnknown: "I don't know this item. Pick one from the list.",
    statUnknown: "Pick the modifier from the list or clear the field.",
    marketNone: "Nothing listed for this right now. Drop a modifier or lower the values.",
    marketFound: "{total} offers, cheapest first.", marketMany: "More than {total} offers, cheapest first.", marketAge: "As of {age} min ago.",
    marketGone: "These offers are gone.", sortBy: "Sort by", sortPrice: "Price", sortGain: "Gain for me",
    rateWear: "Upgrade", rateCareful: "Upgrade with a catch", rateNo: "No upgrade",
    worth: "Worth selling from", worthHint: "Anything cheaper says “Leave it”.", save: "Save", saved: "Saved.",
  },
};
let lang = "de";

export function setLang(next) {
  lang = next in texts ? next : "en";
  document.documentElement.lang = lang;
  for (const node of document.querySelectorAll("[data-t]")) node.textContent = t(node.dataset.t);
}

export function t(key, values = {}) {
  return texts[lang][key].replace(/\{(\w+)\}/g, (_, name) => values[name] ?? "");
}
