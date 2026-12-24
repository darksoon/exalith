-- Der Guide zum Build: Texte, Videos und Entscheidungen der Kampagne als JSON, geprüft in web/guide.js.
ALTER TABLE builds ADD COLUMN guide TEXT NOT NULL DEFAULT '{}';
UPDATE builds SET guide = json_object('videos', json_array(json_object('url', video, 'title', ''))) WHERE video <> '';
