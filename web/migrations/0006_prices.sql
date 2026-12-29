-- Preise der Währungsbörse. `market` hält je Liga-Art (sc, hc) die Übersicht der letzten Woche, fertig zum Ausliefern.
CREATE TABLE market (
  kind TEXT PRIMARY KEY,
  league TEXT NOT NULL,
  hour INTEGER NOT NULL,
  data TEXT NOT NULL
) STRICT, WITHOUT ROWID;
-- Der ganze Verlauf je Ware: "Stunde,Exalted,gehandelt;" hintereinander, wird nur verlängert.
CREATE TABLE prices (
  league TEXT NOT NULL,
  good TEXT NOT NULL,
  hour INTEGER NOT NULL,
  points TEXT NOT NULL,
  PRIMARY KEY (league, good)
) STRICT, WITHOUT ROWID;
