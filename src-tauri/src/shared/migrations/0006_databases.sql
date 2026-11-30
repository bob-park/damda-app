-- A row's property values as JSON (NULL when it has none), so the views need no file reads.
ALTER TABLE pages ADD COLUMN properties TEXT;
