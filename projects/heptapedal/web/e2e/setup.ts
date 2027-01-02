// Runs once before the browser tests (Playwright's globalSetup): checks the browser, starts the
// stand-ins for Supabase and the core, points the app's settings at them, then starts the app; the
// returned function stops all three after the tests
// (specs/019-heptapedal-web-browse/research.md, R8).
import { checkBrowser } from "./browser";
import { startFakeCore } from "./fake-core";
import { startFakeSupabase } from "./fake-supabase";
import { PUBLISHABLE_KEY } from "./fixture";
import startServer from "./server";

export default async function setup(): Promise<() => Promise<void>> {
  checkBrowser();
  const supabase = await startFakeSupabase();
  const core = await startFakeCore();
  // The app runs in this process and reads its settings per request (lib/settings.ts).
  process.env.SUPABASE_URL = supabase.url;
  process.env.SUPABASE_PUBLISHABLE_KEY = PUBLISHABLE_KEY;
  process.env.HEPTA_CORE_URL = core.url;
  // Plain http in the tests.
  process.env.HEPTA_COOKIE_SECURE = "false";
  const stopApp = await startServer();
  return async () => {
    await stopApp();
    await core.stop();
    await supabase.stop();
  };
}
