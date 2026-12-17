-- The exact query from crates/core/src/search.rs (kind=story), prepared like sqlx does.
DEALLOCATE ALL;
PREPARE s(vector, text, uuid, text[], text, bigint) AS
SELECT ent.id, ent.text, ent.tags, ent.language, ent.updated_at,
       (1.0 - (e.embedding <=> $1))::real AS score, 'story' AS kind
FROM story_embeddings_384 e
JOIN stories ent ON ent.id = e.story_id
WHERE e.model = $2 AND ent.user_id = $3
  AND (cardinality($4::text[]) = 0 OR ent.tags @> $4::text[])
  AND ($5::text IS NULL OR ent.language = $5::text)
ORDER BY e.embedding <=> $1
LIMIT $6;

CREATE OR REPLACE FUNCTION bench(uid uuid, mode text, runs int DEFAULT 15)
RETURNS TABLE(user_rows int, plan_mode text, plan text, median_ms numeric, p95_ms numeric, rows_returned int) LANGUAGE plpgsql AS $$
DECLARE j json; ts numeric[] := '{}'; p text; r int; q vector;
BEGIN
  SELECT v INTO q FROM qv;
  EXECUTE format('SET LOCAL plan_cache_mode = %L', mode);
  FOR i IN 1..runs+3 LOOP
    EXECUTE format('EXPLAIN (ANALYZE, TIMING OFF, FORMAT JSON) EXECUTE s(%L, ''intfloat/multilingual-e5-small'', %L, ''{}'', NULL, 10)', q::text, uid) INTO j;
    IF i > 3 THEN ts := ts || (j->0->>'Execution Time')::numeric; END IF;
  END LOOP;
  -- summarise plan as the chain of node types (+ index names)
  WITH RECURSIVE n(node, depth) AS (SELECT j->0->'Plan', 0 UNION ALL
    SELECT c, depth+1 FROM n, json_array_elements(n.node->'Plans') c)
  SELECT string_agg(repeat(' ',depth)||(node->>'Node Type')||coalesce(' ['||(node->>'Index Name')||']',''), ' > ' ORDER BY depth) INTO p FROM n;
  r := (j->0->'Plan'->>'Actual Rows')::numeric::int;
  RETURN QUERY SELECT (SELECT count(*)::int FROM stories WHERE user_id=uid), mode, p,
    round((SELECT percentile_cont(0.5) WITHIN GROUP (ORDER BY x) FROM unnest(ts) x)::numeric,3),
    round((SELECT percentile_cont(0.95) WITHIN GROUP (ORDER BY x) FROM unnest(ts) x)::numeric,3), r;
END $$;


SELECT b.* FROM unnest(ARRAY[100,1000,5000,20000,50000]) n,
  LATERAL (SELECT ('00000000-0000-0000-0000-'||lpad(n::text,12,'0'))::uuid id) u,
  unnest(ARRAY['force_custom_plan','force_generic_plan']) m,
  LATERAL bench(u.id, m) b ORDER BY b.user_rows, b.plan_mode;
