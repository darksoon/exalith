-- Empfohlene Builds von uns: Reihenfolge in der Liste, 0 = keiner. `other` hält Titel, Text und Guide in der zweiten Sprache.
ALTER TABLE builds ADD COLUMN picked INTEGER NOT NULL DEFAULT 0;
ALTER TABLE builds ADD COLUMN other TEXT NOT NULL DEFAULT '{}';
