-- Owner-side indexes for prompts and stories.
CREATE INDEX ON prompts (user_id);
CREATE INDEX ON prompts (user_id, language);
CREATE INDEX ON prompts USING gin (tags);

CREATE INDEX ON stories (user_id);
CREATE INDEX ON stories (user_id, language);
CREATE INDEX ON stories USING gin (tags);

-- Link table: explicit reverse index for "given a story, which prompts
-- is it linked to?". The PK already covers (prompt_id, story_id), so
-- prompt → stories lookups are free.
CREATE INDEX ON prompt_story_links (story_id);

-- Embedding tables: the FK lookup direction we need is "given the
-- embedding row, what is its owner?" — already covered by the PK.
--
-- No HNSW (or other ANN) index intentionally. At Heptapedal's current scale
-- — one user looking through their own hundreds-to-thousands of rows —
-- Postgres picks the per-user btree on `prompts(user_id)` /
-- `stories(user_id)`, joins to the embedding table, and sorts the
-- result. Sequential distance computation over a few thousand
-- 384-dim vectors is sub-millisecond, and an HNSW would be ignored
-- by the planner anyway because the user-filter selectivity wins.
--
-- If a single user ever amasses tens of thousands of rows or a
-- cross-user search surface appears, the reintroduction goes here as
-- a partial HNSW per `(entity_table, model)`.
