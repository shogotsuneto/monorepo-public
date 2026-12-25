// Runs once before the browser tests (Playwright's globalSetup): checks the browser, then starts the
// app; the returned function stops it after the tests.
import { checkBrowser } from "./browser";
import startServer from "./server";

export default async function setup(): Promise<() => Promise<void>> {
  checkBrowser();
  return startServer();
}
