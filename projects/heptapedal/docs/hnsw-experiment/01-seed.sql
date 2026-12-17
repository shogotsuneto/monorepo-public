CREATE OR REPLACE FUNCTION rand_unit_vec(dim int) RETURNS vector LANGUAGE sql VOLATILE AS $$
  WITH a AS (SELECT array_agg(random()*2-1) v FROM generate_series(1,dim))
  SELECT l2_normalize(v::vector) FROM a
$$;
-- target users + background users
INSERT INTO users (id, email)
SELECT ('00000000-0000-0000-0000-' || lpad(n::text,12,'0'))::uuid, 'u'||n||'@x' FROM unnest(ARRAY[100,1000,5000,20000,50000]) n;
INSERT INTO users (email) SELECT 'bg'||g||'@x' FROM generate_series(1,300) g;

INSERT INTO stories (user_id, text)
SELECT u.id, 'story '||g FROM users u
CROSS JOIN LATERAL generate_series(1, CASE WHEN u.email LIKE 'bg%' THEN 1000 ELSE split_part(split_part(u.email,'@',1),'u',2)::int END) g;

INSERT INTO story_embeddings_384 (story_id, model, embedding)
SELECT id, 'intfloat/multilingual-e5-small', rand_unit_vec(384) FROM stories;

VACUUM ANALYZE stories; VACUUM ANALYZE story_embeddings_384;
SELECT count(*) total, pg_size_pretty(pg_total_relation_size('story_embeddings_384')) emb_size FROM story_embeddings_384;
-- a fixed query vector for all runs
CREATE TABLE qv AS SELECT rand_unit_vec(384) v;
