-- Full-text index of page titles and bodies. Trigram, so any substring of 3+ characters
-- matches, which is what Korean needs (no spaces between the parts of a word).
CREATE VIRTUAL TABLE page_text USING fts5(
  page_id UNINDEXED,
  workspace_id UNINDEXED,
  title,
  body,
  tokenize = 'trigram'
);
