# HNSW vs. no ANN index: experiment

The embedding tables carry no HNSW (or other ANN) index — see the comment in
`migrations/20260508034014_create_indexes.sql`. This records an experiment run
to test that decision against real Postgres behaviour rather than reasoning
alone. The scripts to reproduce it are in [`hnsw-experiment/`](hnsw-experiment/).

**Result:** the decision holds. The reasons differ from the ones in the
migration comment, which is kept as-is: editing an applied migration changes
its sqlx checksum and would fail `sqlx migrate run` on existing databases.
`CLAUDE.md` carries the corrected rationale:

- The planner does **not** ignore an HNSW index under the per-user filter. With
  a custom plan it picks HNSW for every user size tested.
- When it does, results go **silently missing**. HNSW returns its
  `ef_search` nearest candidates across *all* users, and the `user_id` filter is
  applied only afterwards. A user with 100 rows got **0 of 10** results.
- pgvector 0.8's iterative scan brings the row count back, but makes small
  users **hundreds of times slower** than the plain btree + sort.
- Without HNSW, the btree + sort plan is always exact and fast at the target
  scale. But it isn't "sub-millisecond for a few thousand rows": 1,000 rows took
  about 1.7 ms.

Run 2026-09-22.

## Setup

- `pgvector/pgvector:pg17` image: PostgreSQL 17.11, pgvector 0.8.6.
  Container flags: `shared_buffers=512MB`, `maintenance_work_mem=1GB`.
- Host: Apple M3 Pro, Docker Desktop VM with 12 CPUs and 8 GB of memory.
- The schema comes from the repo's own `migrations/`, applied in order.
- Data: `story_embeddings_384` holds **376,100 rows** (620 MB with indexes):
  - 300 background users × 1,000 stories each.
  - Five target users with 100 / 1,000 / 5,000 / 20,000 / 50,000 stories.
- Vectors are uniformly random 384-dim unit vectors. The same fixed random
  query vector is used for every run.
- The query is the exact one from `crates/core/src/search.rs` (story kind,
  no tag or language filter, `LIMIT 10`). It runs as a prepared statement,
  like sqlx does. Postgres can plan a prepared statement two ways, so each
  one was measured with the plan forced by `plan_cache_mode`:
  - `force_custom_plan` plans with the actual `user_id` value.
  - `force_generic_plan` plans without knowing the value.

  With the default `auto` mode, Postgres uses custom plans for the first five
  executions of a statement. After that it may switch to a generic plan.
- Latency is the median of 15 warm runs of `EXPLAIN (ANALYZE, TIMING OFF)`
  execution time.

## Results

### 1. No ANN index (current schema)

The plan is the same in every case: Bitmap Index Scan on
`stories (user_id, language)` → nested loop into the embedding PK → Sort →
Limit. For the larger users, the custom plan adds a Gather Merge (parallel
workers) or switches to a hash join. Every run returned the correct 10 rows.

| user rows | custom plan | generic plan |
|----------:|------------:|-------------:|
|       100 |     0.17 ms |      0.18 ms |
|     1,000 |      1.7 ms |       1.7 ms |
|     5,000 |      8.1 ms |       9.2 ms |
|    20,000 |       22 ms |        53 ms |
|    50,000 |       69 ms |       126 ms |

The cost grows linearly, at roughly 1.7 µs per vector. In the generic-plan
column, parallelism is lost at 20k+ rows.

### 2. With `CREATE INDEX … USING hnsw (embedding vector_cosine_ops)`

- **Build:** 2 min 11 s over 376k rows. The index is **735 MB**, bigger than
  the 588 MB heap.
- **Plan choice:** with a custom plan, the planner chose the HNSW index scan
  for **every** target user, 100 through 50,000 rows. With a generic plan it
  stayed on the btree plan shown above.
- **Correctness under the HNSW plan** (defaults: `hnsw.ef_search = 40`,
  `hnsw.iterative_scan = off`):

| user rows | latency | rows returned (of `LIMIT 10`) |
|----------:|--------:|------------------------------:|
|       100 | 0.77 ms |                             0 |
|     1,000 | 0.77 ms |                             0 |
|     5,000 | 0.77 ms |                             5 |
|    20,000 | 0.78 ms |                             7 |
|    50,000 | 0.77 ms |                             9 |

  The index hands back about 40 global nearest neighbours. Only the ones that
  belong to the caller survive the filter, so the smaller the user, the fewer
  rows come back. Nothing errors: the search just returns fewer results, or
  none. Under the default `auto` plan cache mode this would hit the first
  executions of every prepared statement, on every connection.

### 3. HNSW + iterative scan (pgvector ≥ 0.8), custom plan

Iterative scan keeps pulling candidates from the index until `LIMIT` is
filled, so all 10 rows come back. The cost moves to the small users, who must
wade through the most foreign rows:

| user rows | `relaxed_order` | `strict_order` | no index (for reference) |
|----------:|----------------:|---------------:|-------------------------:|
|       100 |           80 ms |          78 ms |                  0.17 ms |
|     1,000 |           27 ms |          31 ms |                   1.7 ms |
|     5,000 |          1.6 ms |          27 ms |                   8.1 ms |
|    20,000 |          1.4 ms |          2.0 ms |                    22 ms |
|    50,000 |          1.4 ms |          1.5 ms |                    69 ms |

HNSW only wins once a single user holds several thousand rows. Below that, it
is a large regression for exactly the users Heptapedal expects to have.

### Caveat: recall numbers are not meaningful here

Uniformly random high-dimensional vectors are a worst case for HNSW. There is
no neighbourhood structure, and all the distances concentrate. Even
*unfiltered*, the index found only about 0.5 of the true top-10 on this data.
The filtered HNSW runs also had very low overlap with the exact top-10
(0–6 of 10), but that overlap reflects the synthetic data, not what real e5
embeddings would give. The conclusions above rely only on things the vector
distribution barely affects:

- which plan the planner chooses,
- how many rows come back,
- the latency of the exact btree + sort plan.

Measuring actual recall would need real (or realistically clustered)
embeddings.

## Implications

- **Keep the embedding tables index-free at the current scale.** The exact
  plan costs single-digit milliseconds up to about 5k rows per user, and it is
  always correct.
- **Adding an HNSW index is not a free, planner-guarded change.** The planner
  will start using it for small users, and results will go missing. Any
  reintroduction needs these, together:
  - `hnsw.iterative_scan` (or a larger `ef_search`), to keep the result count;
  - acceptance of the latency cost for small users, or a way to steer small
    users away from the index (for example, per-user partitioning or a
    different query shape);
  - a recall check on real embeddings.
- Linear-scan latency is around 1.7 µs per row. The point where HNSW starts
  to pay off is therefore somewhere in the **several-thousand to
  tens-of-thousands of rows per user** range.

## Reproducing

Use a throwaway container. No volume is mounted, and it listens on a separate
port, so the compose database is untouched:

```bash
docker run -d --rm --name hnsw-exp -e POSTGRES_PASSWORD=password -e POSTGRES_DB=hepta \
  -p 55432:5432 -v "$PWD/docker/init.sql:/docker-entrypoint-initdb.d/init.sql:ro" \
  --shm-size=1g pgvector/pgvector:pg17 \
  -c shared_buffers=512MB -c maintenance_work_mem=1GB -c max_parallel_maintenance_workers=4

psql() { docker exec -i "$@" hnsw-exp psql -q -U postgres -d hepta; }
for f in migrations/*.sql; do psql < "$f"; done
psql < docs/hnsw-experiment/01-seed.sql     # ~30 s: 376k rows + fixed query vector
psql < docs/hnsw-experiment/02-bench.sql    # latency + plan, no ANN index
psql < docs/hnsw-experiment/03-hnsw.sql     # build HNSW (~2 min)
psql < docs/hnsw-experiment/02-bench.sql    # latency + plan, with HNSW

# rows returned / overlap with exact top-10, per plan mode and iterative-scan setting
for iter in off relaxed_order strict_order; do
  for m in force_custom_plan force_generic_plan; do
    psql -e PGOPTIONS="-c plan_cache_mode=$m -c hnsw.iterative_scan=$iter" < docs/hnsw-experiment/04-recall.sql
  done
done
# iterative-scan latency: rerun 02-bench.sql with PGOPTIONS="-c hnsw.iterative_scan=relaxed_order"

docker stop hnsw-exp   # --rm removes it
```
