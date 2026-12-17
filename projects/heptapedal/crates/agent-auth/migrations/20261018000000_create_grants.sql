-- The client's self-asserted name, carried from the pending authorization to
-- the grant it becomes, for the connected-apps page. Codes issued before this
-- column existed simply have none.
ALTER TABLE authorization_codes ADD COLUMN client_name TEXT;

-- A grant: one connected app, created when a code granting `offline_access`
-- is exchanged at /token. It is what the user sees and revokes on hepta's
-- connected-apps page; deleting it ends every refresh token issued under it.
-- A code without `offline_access` yields a lone short-lived access token and
-- no grant: there is nothing lasting to revoke.
CREATE TABLE grants (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    -- The Supabase user id (`sub`), as on authorization_codes.
    user_id UUID NOT NULL,
    client_id TEXT NOT NULL,
    client_name TEXT,
    -- What the user approved; a refresh can narrow it, never widen it.
    scope TEXT NOT NULL,
    resource TEXT NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    -- The last refresh: how recently the app actually used the connection.
    last_used_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX grants_user_id_idx ON grants (user_id);

-- Refresh tokens, rotated on every use. All tokens of one grant form its
-- family: a used token is kept (used_at set) until it expires, so presenting
-- it again is recognized as reuse — a sign it was stolen — and the whole
-- grant is revoked.
CREATE TABLE refresh_tokens (
    -- SHA-256 of the token, like authorization codes.
    token_hash BYTEA PRIMARY KEY,
    grant_id UUID NOT NULL REFERENCES grants (id) ON DELETE CASCADE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    -- Set when the token is exchanged for its successor.
    used_at TIMESTAMPTZ,
    expires_at TIMESTAMPTZ NOT NULL
);

CREATE INDEX refresh_tokens_grant_id_idx ON refresh_tokens (grant_id);
CREATE INDEX refresh_tokens_expires_at_idx ON refresh_tokens (expires_at);
