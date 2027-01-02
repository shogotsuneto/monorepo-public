"use server";
// Sign-in: the email and password go from this form to Supabase's password grant, on the server,
// and the access token it answers becomes the session cookie. Neither the password nor the token is
// logged (specs/019-heptapedal-web-browse/research.md, R3; contracts/frontend.md, "Sign-in").
import { redirect } from "next/navigation";
import { setSession } from "../../lib/session";
import { readSettings } from "../../lib/settings";

// Where to go after signing in: a path on this site only, otherwise /browse. The value is parsed
// the way a browser parses it, not matched against patterns: a browser drops tabs and newlines and
// reads "\" as "/", so "/\t/example.com" is another site to it.
const INTERNAL = "http://internal.invalid";
function safeNext(next: FormDataEntryValue | null): string {
  if (typeof next !== "string" || !next.startsWith("/")) return "/browse";
  let url: URL;
  try {
    url = new URL(next, INTERNAL);
  } catch {
    return "/browse";
  }
  if (url.origin !== INTERNAL) return "/browse";
  return url.pathname + url.search;
}

// How long sign-in waits for Supabase before saying it is unavailable.
const SUPABASE_TIMEOUT_MS = 10_000;

function retry(error: "credentials" | "unavailable", next: FormDataEntryValue | null): string {
  const query = new URLSearchParams({ error });
  if (typeof next === "string" && next) query.set("next", next);
  return `/login?${query}`;
}

type Grant = { access_token?: unknown; expires_in?: unknown };

export async function signIn(form: FormData): Promise<void> {
  const next = form.get("next");
  const email = form.get("email");
  const password = form.get("password");
  const settings = readSettings();
  if (!settings) redirect(retry("unavailable", next));
  if (typeof email !== "string" || typeof password !== "string" || !email || !password) {
    redirect(retry("credentials", next));
  }

  let response: Response;
  try {
    response = await fetch(`${settings.supabaseUrl}/auth/v1/token?grant_type=password`, {
      method: "POST",
      headers: { apikey: settings.publishableKey, "content-type": "application/json" },
      body: JSON.stringify({ email, password }),
      cache: "no-store",
      signal: AbortSignal.timeout(SUPABASE_TIMEOUT_MS),
    });
  } catch (e) {
    console.error(`sign-in: Supabase not reachable or too slow: ${(e as Error).message}`);
    redirect(retry("unavailable", next));
  }
  if (response.status === 400) {
    console.info("sign-in: refused");
    redirect(retry("credentials", next));
  }
  const grant = (response.ok ? await response.json().catch(() => ({})) : {}) as Grant;
  if (typeof grant.access_token !== "string" || typeof grant.expires_in !== "number") {
    console.error(`sign-in: Supabase answered ${response.status} without a session`);
    redirect(retry("unavailable", next));
  }
  await setSession(grant.access_token, grant.expires_in);
  redirect(safeNext(next));
}
