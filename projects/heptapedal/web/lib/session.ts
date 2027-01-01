// The session cookie: the Supabase access token, set and read by the frontend's server only
// (specs/019-heptapedal-web-browse/research.md, R4; contracts/frontend.md, "Session cookie").
// Its name differs from the Leptos UI's: cookies are per host, not per port, so on localhost the two
// would otherwise overwrite each other. Server code only.
import { cookies } from "next/headers";
import { cookieSecure } from "./settings";

// The __Host- prefix makes the browser enforce Secure, Path=/ and no Domain; browsers refuse it
// without Secure, so local plain http uses the unprefixed name.
function cookieName(secure: boolean): string {
  return secure ? "__Host-hepta_web_session" : "hepta_web_session";
}

export async function readSession(): Promise<string | undefined> {
  return (await cookies()).get(cookieName(cookieSecure()))?.value || undefined;
}

export async function setSession(accessToken: string, maxAgeSeconds: number): Promise<void> {
  const secure = cookieSecure();
  (await cookies()).set(cookieName(secure), accessToken, {
    httpOnly: true,
    sameSite: "lax",
    secure,
    path: "/",
    maxAge: maxAgeSeconds,
  });
}

// Removes the cookie with the attributes it was set with: a __Host- removal without Secure would be
// refused by the browser and never clear it.
export async function clearSession(): Promise<void> {
  const secure = cookieSecure();
  (await cookies()).set(cookieName(secure), "", {
    httpOnly: true,
    sameSite: "lax",
    secure,
    path: "/",
    maxAge: 0,
  });
}
