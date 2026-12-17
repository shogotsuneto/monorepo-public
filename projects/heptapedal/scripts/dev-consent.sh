#!/usr/bin/env bash
# Print a URL that opens hepta's OAuth consent page (/oauth/consent) on a fake
# authorization request, for previewing the page locally without ChatGPT.
#
# The real flow starts at agent-auth's /authorize, which needs an https CIMD
# client_id on a public host, so it can't be driven from localhost. Instead
# this inserts the row /authorize would have stored straight into agent-auth's
# `pending_authorizations` table. The page, its API calls, and approve / deny
# are then the real thing.
#
# Prereqs: agent-auth (cargo run -p hepta-agent-auth) and hepta
# (scripts/preview.sh) running with the OAuth variables of .envrc set. See
# docs/agent-oauth.md ("Previewing the consent page").
#
# Usage: scripts/dev-consent.sh [scope]     (default: "read write")
#
# Overrides: DEV_CONSENT_CLIENT_ID, DEV_CONSENT_CLIENT_NAME (empty = none),
# DEV_CONSENT_REDIRECT_URI. The default redirect URI is a loopback page, so
# approving lands back on hepta (a 404, with ?code=… in the address bar)
# rather than sending a fake code to a real site.
set -euo pipefail

: "${AGENT_AUTH_DATABASE_URL:?AGENT_AUTH_DATABASE_URL not set — run 'direnv allow' (or 'source .envrc') first}"
: "${AGENT_AUTH_CONSENT_URL:?AGENT_AUTH_CONSENT_URL not set}"
: "${AGENT_AUTH_RESOURCE:?AGENT_AUTH_RESOURCE not set}"

hepta="${AGENT_AUTH_CONSENT_URL%/oauth/consent}"
# hepta serves its RFC 9728 metadata only with OAuth on; without it the page
# just says "Connecting apps isn't available on this server".
if [ "$(curl -s -o /dev/null -w '%{http_code}' "$hepta/.well-known/oauth-protected-resource/mcp")" != 200 ]; then
  echo "hepta at $hepta isn't running with OAuth on: start it with HEPTA_MCP_RESOURCE and" >&2
  echo "HEPTA_AGENT_AUTH_ISSUERS set (see .envrc.example)." >&2
  exit 1
fi

scope="${1:-read write}"
client_id="${DEV_CONSENT_CLIENT_ID:-https://chatgpt.com/oauth/client.json}"
client_name="${DEV_CONSENT_CLIENT_NAME-ChatGPT}"
redirect_uri="${DEV_CONSENT_REDIRECT_URI:-$hepta/dev-oauth-callback}"

# Same shape as agent-auth's ids: 32 random bytes, base64url, no padding.
id="$(openssl rand 32 | base64 | tr '+/' '-_' | tr -d '=\n')"

psql "$AGENT_AUTH_DATABASE_URL" -q -v ON_ERROR_STOP=1 \
  -v id="$id" -v client_id="$client_id" -v client_name="$client_name" \
  -v redirect_uri="$redirect_uri" -v scope="$scope" -v resource="$AGENT_AUTH_RESOURCE" <<'SQL'
INSERT INTO pending_authorizations
    (id, client_id, client_name, redirect_uri, scope, state, code_challenge, resource, expires_at)
VALUES
    (:'id', :'client_id', NULLIF(:'client_name', ''), :'redirect_uri', :'scope', 'dev-state',
     -- RFC 7636 Appendix B: the code redeems at /token with
     -- code_verifier=dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk.
     'E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM',
     :'resource', now() + interval '10 minutes');
SQL

echo "${AGENT_AUTH_CONSENT_URL}?authorization_id=${id}"
echo "(valid for 10 minutes, single use)" >&2
