-- User-issued opaque bearer tokens — personal access tokens (PATs). A logged-in
-- user mints named tokens; a client sends one as `Authorization: Bearer
-- <token>`; the server hashes it and looks it up here to resolve the owning
-- user. Today the only surface that accepts a PAT is MCP, but the credential is
-- deliberately surface-agnostic: a per-token scope (mcp / a future REST API)
-- would be an added column here, not a rename.
--
-- Only the SHA-256 hash of the token is stored (the token is high-entropy
-- random, so a fast hash is appropriate — no slow KDF). The plaintext is shown
-- to the user once at creation and never persisted. `token_prefix` keeps the
-- first few characters for display in the management UI.
CREATE TABLE personal_access_tokens (
    id           UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id      UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    name         TEXT NOT NULL,
    token_hash   BYTEA NOT NULL UNIQUE,
    token_prefix TEXT NOT NULL,
    created_at   TIMESTAMPTZ NOT NULL DEFAULT now(),
    last_used_at TIMESTAMPTZ,
    revoked_at   TIMESTAMPTZ
);

-- "list this user's tokens" in the management UI. Resolution by token_hash is
-- already covered by the UNIQUE constraint's index.
CREATE INDEX ON personal_access_tokens (user_id);
