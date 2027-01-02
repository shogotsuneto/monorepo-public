// The frontend server's settings, read from its environment on each request, never at build time
// and never with a NEXT_PUBLIC_ prefix, so none reaches the browser. The names are the ones the
// hepta server reads, so heptapedal's .envrc serves both
// (specs/019-heptapedal-web-browse/research.md, R6). Server code only: importing it from client
// code fails the build.
import "server-only";

export type Settings = {
  supabaseUrl: string;
  publishableKey: string;
  coreUrl: string;
  cookieSecure: boolean;
};

const REQUIRED = ["SUPABASE_URL", "SUPABASE_PUBLISHABLE_KEY", "HEPTA_CORE_URL"] as const;

// The settings, or null when a required one is missing (logged by name, never by value).
export function readSettings(): Settings | null {
  const missing = REQUIRED.filter((name) => !process.env[name]);
  if (missing.length > 0) {
    console.error(`settings: not set: ${missing.join(", ")}`);
    return null;
  }
  const secure = process.env.HEPTA_COOKIE_SECURE;
  return {
    supabaseUrl: trimSlash(process.env.SUPABASE_URL!),
    publishableKey: process.env.SUPABASE_PUBLISHABLE_KEY!,
    coreUrl: trimSlash(process.env.HEPTA_CORE_URL!),
    // Secure unless explicitly turned off, as for the hepta server.
    cookieSecure: secure !== "false" && secure !== "0",
  };
}

// Whether cookies are Secure, without the other settings (the cookie's name depends on it).
export function cookieSecure(): boolean {
  const secure = process.env.HEPTA_COOKIE_SECURE;
  return secure !== "false" && secure !== "0";
}

function trimSlash(url: string): string {
  return url.replace(/\/+$/, "");
}
