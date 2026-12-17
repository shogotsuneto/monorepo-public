\timing on
CREATE INDEX story_emb_hnsw ON story_embeddings_384 USING hnsw (embedding vector_cosine_ops);
SELECT pg_size_pretty(pg_relation_size('story_emb_hnsw')) hnsw_size,
       pg_size_pretty(pg_relation_size('story_embeddings_384')) heap_size;
ANALYZE story_embeddings_384;
