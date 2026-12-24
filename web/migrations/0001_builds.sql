-- Creator melden sich mit einem geheimen Schlüssel an. Gespeichert wird nur dessen SHA-256.
CREATE TABLE creators (
  handle TEXT PRIMARY KEY,
  name TEXT NOT NULL,
  bio TEXT NOT NULL DEFAULT '',
  links TEXT NOT NULL DEFAULT '[]',
  key_hash TEXT NOT NULL UNIQUE,
  state TEXT NOT NULL DEFAULT 'pending' CHECK (state IN ('pending', 'public', 'blocked')),
  created INTEGER NOT NULL,
  updated INTEGER NOT NULL
) STRICT;

-- link: nur wer den Link hat. pending: soll in die Liste, wartet auf Prüfung. blocked: gesperrt.
CREATE TABLE builds (
  id TEXT PRIMARY KEY,
  title TEXT NOT NULL,
  about TEXT NOT NULL DEFAULT '',
  lang TEXT NOT NULL CHECK (lang IN ('de', 'en')),
  video TEXT NOT NULL DEFAULT '',
  tags TEXT NOT NULL DEFAULT '[]',
  class TEXT NOT NULL,
  ascendancy TEXT NOT NULL,
  level INTEGER NOT NULL,
  skill TEXT NOT NULL,
  data TEXT NOT NULL,
  pob TEXT NOT NULL,
  changes TEXT NOT NULL DEFAULT '[]',
  creator TEXT REFERENCES creators (handle) ON DELETE SET NULL,
  key_hash TEXT NOT NULL,
  state TEXT NOT NULL DEFAULT 'link' CHECK (state IN ('link', 'pending', 'public', 'blocked')),
  created INTEGER NOT NULL,
  updated INTEGER NOT NULL
) STRICT;
CREATE INDEX builds_public ON builds (state, updated DESC);
CREATE INDEX builds_creator ON builds (creator, state, updated DESC);

CREATE TABLE reports (
  id INTEGER PRIMARY KEY,
  kind TEXT NOT NULL CHECK (kind IN ('build', 'creator')),
  target TEXT NOT NULL,
  reason TEXT NOT NULL,
  note TEXT NOT NULL DEFAULT '',
  done INTEGER NOT NULL DEFAULT 0,
  created INTEGER NOT NULL
) STRICT;
CREATE INDEX reports_open ON reports (done, created);
