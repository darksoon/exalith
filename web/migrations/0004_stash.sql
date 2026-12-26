-- Die Kiste aus der App, freiwillig und nur für den Besitzer. Der Schlüssel der App darf nur hineinschreiben.
CREATE TABLE stashes (
  user TEXT PRIMARY KEY REFERENCES users (id) ON DELETE CASCADE,
  key_hash TEXT NOT NULL UNIQUE,
  data TEXT,
  updated INTEGER NOT NULL
) STRICT;
