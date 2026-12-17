-- Top-10 correctness of the app query vs. an exact scan, per target user.
-- plpgsql static SQL is a cached prepared plan, so plan_cache_mode applies to
-- it the way it does to sqlx. Set plan_cache_mode / hnsw.iterative_scan per
-- session via PGOPTIONS (see ../hnsw-experiment.md).
CREATE OR REPLACE FUNCTION app_search(q vector, uid uuid, lim bigint) RETURNS SETOF uuid LANGUAGE plpgsql AS $$
BEGIN RETURN QUERY
SELECT ent.id FROM story_embeddings_384 e JOIN stories ent ON ent.id = e.story_id
WHERE e.model = 'intfloat/multilingual-e5-small' AND ent.user_id = uid
ORDER BY e.embedding <=> q LIMIT lim;
END $$;
CREATE OR REPLACE FUNCTION exact_search(q vector, uid uuid, lim bigint) RETURNS SETOF uuid LANGUAGE sql AS $$
SELECT ent.id FROM story_embeddings_384 e JOIN stories ent ON ent.id = e.story_id
WHERE ent.user_id = uid ORDER BY (e.embedding <=> q) + 0 LIMIT lim;  -- "+ 0" defeats the index
$$;
SELECT n AS user_rows, current_setting('plan_cache_mode') AS mode,
  coalesce(current_setting('hnsw.iterative_scan', true), 'off') AS iterative_scan,
  (SELECT count(*) FROM app_search(q.v, u.id, 10)) AS returned,
  (SELECT count(*) FROM app_search(q.v, u.id, 10) a WHERE a IN (SELECT exact_search(q.v, u.id, 10))) AS correct_of_10
FROM qv q, unnest(ARRAY[100,1000,5000,20000,50000]) n,
 LATERAL (SELECT ('00000000-0000-0000-0000-'||lpad(n::text,12,'0'))::uuid id) u ORDER BY 1;
