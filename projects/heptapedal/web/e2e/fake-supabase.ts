// A stand-in for Supabase's sign-in (GoTrue's password grant) in the browser tests, answering the
// way the frontend reads it (specs/019-heptapedal-web-browse/contracts/frontend.md, "Sign-in").
import { ACCOUNTS, EXPIRES_IN, PASSWORD, PUBLISHABLE_KEY } from "./fixture";
import { body, json, listen, type Running } from "./listen";

export function startFakeSupabase(): Promise<Running> {
  return listen(async (req, res) => {
    const url = new URL(req.url ?? "/", "http://fake");
    if (
      req.method !== "POST" ||
      url.pathname !== "/auth/v1/token" ||
      url.searchParams.get("grant_type") !== "password"
    ) {
      return json(res, 404, { error: "not_found" });
    }
    if (req.headers.apikey !== PUBLISHABLE_KEY) {
      return json(res, 401, { error: "no_api_key" });
    }
    let credentials: { email?: unknown; password?: unknown };
    try {
      credentials = JSON.parse(await body(req)) as typeof credentials;
    } catch {
      return json(res, 400, { error: "invalid_request" });
    }
    if (credentials.email === ACCOUNTS.down.email) {
      return json(res, 500, { error: "unexpected_failure" });
    }
    const account = Object.values(ACCOUNTS).find((a) => a.email === credentials.email);
    if (!account || credentials.password !== PASSWORD) {
      return json(res, 400, { error: "invalid_grant", error_description: "Invalid login credentials" });
    }
    json(res, 200, {
      access_token: account.token,
      token_type: "bearer",
      expires_in: EXPIRES_IN,
      refresh_token: "not-used",
    });
  });
}
