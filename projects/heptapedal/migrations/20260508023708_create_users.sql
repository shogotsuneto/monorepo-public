-- Guard: the extensions are substrate, installed once by a superuser out of band
-- (locally docker/init.sql at container init; in production sql/bootstrap.sql in
-- heptapedal-infra), never by the migrations — `vector` in particular is neither
-- trusted nor superuser-installable by app_user, so creating it here would mean
-- granting the migrate Job superuser permanently for a one-time action. This runs
-- first (it's the first migration) so a missing extension fails fast with a
-- pointed message instead of a later, opaque `type "vector" does not exist`. It
-- only reads pg_extension, so it needs no privileges of its own. (issue #59)
DO $$
DECLARE missing text;
BEGIN
    SELECT string_agg(e, ', ') INTO missing
    FROM unnest(ARRAY['vector', 'pgcrypto', 'pg_trgm']) AS e
    WHERE NOT EXISTS (SELECT 1 FROM pg_extension WHERE extname = e);

    IF missing IS NOT NULL THEN
        RAISE EXCEPTION
            'missing PostgreSQL extensions: %. Run the database bootstrap as a superuser first (locally docker/init.sql; in production sql/bootstrap.sql in heptapedal-infra).',
            missing;
    END IF;
END $$;

CREATE TABLE users (
    id           UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    email        TEXT NOT NULL UNIQUE,
    display_name TEXT,
    created_at   TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at   TIMESTAMPTZ NOT NULL DEFAULT now()
);