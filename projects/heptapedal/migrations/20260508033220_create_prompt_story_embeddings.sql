-- Registry of embedding models. `name` matches what `ModelConfig` sets
-- in code and what the TEI container is started with.
CREATE TABLE embedding_models (
    name       TEXT     PRIMARY KEY,  -- 'intfloat/multilingual-e5-small', ...
    dimensions SMALLINT NOT NULL,     -- 384, 768, 1024, ...
    is_active  BOOLEAN  NOT NULL DEFAULT true
);

INSERT INTO embedding_models (name, dimensions) VALUES
    ('intfloat/multilingual-e5-small', 384);

-- Per-entity embedding tables, sharded by vector dimension (pgvector's
-- VECTOR(N) fixes the dimension in the column type). The `target`
-- discriminator from the previous schema is gone — each table *is* the
-- target, which simplifies queries and lets each table carry its own
-- HNSW indexes without a partial predicate on `target`.
--
-- Supporting a new dimension means adding sibling tables
-- `prompt_embeddings_<N>` and `story_embeddings_<N>` in a new
-- migration, not a new row anywhere.

CREATE TABLE prompt_embeddings_384 (
    prompt_id UUID NOT NULL REFERENCES prompts(id) ON DELETE CASCADE,
    model     TEXT NOT NULL REFERENCES embedding_models(name),

    embedding VECTOR(384) NOT NULL,

    PRIMARY KEY (prompt_id, model)
);

CREATE TABLE story_embeddings_384 (
    story_id  UUID NOT NULL REFERENCES stories(id) ON DELETE CASCADE,
    model     TEXT NOT NULL REFERENCES embedding_models(name),

    embedding VECTOR(384) NOT NULL,

    PRIMARY KEY (story_id, model)
);
