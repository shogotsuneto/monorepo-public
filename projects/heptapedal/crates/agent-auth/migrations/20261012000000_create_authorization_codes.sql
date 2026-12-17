-- Authorization codes issued when the user approves a pending authorization,
-- waiting to be exchanged at /token. Separate from pending_authorizations: a
-- code exists only after the user decided, carries who decided (user_id), and
-- lives about a minute rather than ten.
CREATE TABLE authorization_codes (
    -- SHA-256 of the code. The code itself goes only to the client, in the
    -- redirect; a leaked table can't be redeemed.
    code_hash BYTEA PRIMARY KEY,
    -- The approving user: the Supabase user id (`sub`), which is also
    -- hepta's users.id. Not a foreign key — hepta's tables live in another
    -- database.
    user_id UUID NOT NULL,
    -- Copied from the pending authorization; /token checks the exchange
    -- against them (client_id, redirect_uri, PKCE) and binds the token to
    -- scope and resource.
    client_id TEXT NOT NULL,
    redirect_uri TEXT NOT NULL,
    scope TEXT NOT NULL,
    code_challenge TEXT NOT NULL,
    resource TEXT NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    expires_at TIMESTAMPTZ NOT NULL
);

-- Expired rows are purged opportunistically by expires_at.
CREATE INDEX authorization_codes_expires_at_idx ON authorization_codes (expires_at);
