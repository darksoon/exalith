-- Konto, freiwillig. Die Kennung ist zufällig, nie die SteamID.
CREATE TABLE users (
  id TEXT PRIMARY KEY,
  created INTEGER NOT NULL,
  seen INTEGER NOT NULL
) STRICT;
CREATE INDEX users_seen ON users (seen);

CREATE TABLE identities (
  provider TEXT NOT NULL CHECK (provider IN ('steam', 'discord', 'ggg')),
  subject TEXT NOT NULL,
  user TEXT NOT NULL REFERENCES users (id) ON DELETE CASCADE,
  created INTEGER NOT NULL,
  PRIMARY KEY (provider, subject)
) STRICT;
CREATE INDEX identities_user ON identities (user);

-- Gespeichert wird nur der SHA-256 des Cookies.
CREATE TABLE sessions (
  hash TEXT PRIMARY KEY,
  user TEXT NOT NULL REFERENCES users (id) ON DELETE CASCADE,
  created INTEGER NOT NULL,
  seen INTEGER NOT NULL
) STRICT;
CREATE INDEX sessions_user ON sessions (user);
CREATE INDEX sessions_seen ON sessions (seen);

-- Begonnene Anmeldungen, 10 Minuten gültig, genau einmal verwendbar.
CREATE TABLE logins (
  hash TEXT PRIMARY KEY,
  lang TEXT NOT NULL CHECK (lang IN ('de', 'en')),
  expires INTEGER NOT NULL
) STRICT;
CREATE INDEX logins_expires ON logins (expires);

CREATE TABLE saved (
  user TEXT NOT NULL REFERENCES users (id) ON DELETE CASCADE,
  build TEXT NOT NULL REFERENCES builds (id) ON DELETE CASCADE,
  created INTEGER NOT NULL,
  PRIMARY KEY (user, build)
) STRICT;
CREATE INDEX saved_build ON saved (build);

ALTER TABLE builds ADD COLUMN owner TEXT REFERENCES users (id) ON DELETE SET NULL;
ALTER TABLE creators ADD COLUMN owner TEXT REFERENCES users (id) ON DELETE SET NULL;
CREATE INDEX builds_owner ON builds (owner, updated DESC);
CREATE UNIQUE INDEX creators_owner ON creators (owner) WHERE owner IS NOT NULL;
CREATE INDEX builds_key ON builds (key_hash);
