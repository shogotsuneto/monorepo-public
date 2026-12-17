-- Authorization requests that passed validation at /authorize and are waiting
-- for the user's decision on hepta's consent page. The row is the server-side
-- copy of the request: approve issues exactly what is stored here, so the
-- consent page can't widen the scope or change where the code goes.
CREATE TABLE pending_authorizations (
    -- The authorization_id handed to the consent page: 256 random bits,
    -- base64url. Unguessable and short-lived; approving still requires the
    -- user's own Supabase JWT.
    id TEXT PRIMARY KEY,
    -- The CIMD client_id (an HTTPS URL), and the display name its metadata
    -- document gave, captured at request time for the consent page.
    client_id TEXT NOT NULL,
    client_name TEXT,
    -- Exact-matched against the client's metadata at /authorize.
    redirect_uri TEXT NOT NULL,
    -- Space-separated, canonical order (see agent-auth's SCOPES_SUPPORTED).
    scope TEXT NOT NULL,
    -- Opaque client value, echoed back on the redirect. Not every client
    -- sends one (PKCE covers CSRF in OAuth 2.1).
    state TEXT,
    -- PKCE S256 challenge (base64url SHA-256 of the verifier).
    code_challenge TEXT NOT NULL,
    -- RFC 8707 resource the token will be bound to (its `aud`).
    resource TEXT NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    expires_at TIMESTAMPTZ NOT NULL
);

-- Expired rows are purged opportunistically by expires_at.
CREATE INDEX pending_authorizations_expires_at_idx ON pending_authorizations (expires_at);
