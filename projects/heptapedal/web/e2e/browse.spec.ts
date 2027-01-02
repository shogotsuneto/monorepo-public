// Sign-in, the list and sign-out, against the stand-ins for Supabase and the core (e2e/setup.ts)
// (specs/019-heptapedal-web-browse/contracts/frontend.md).
import { expect, type Page, test } from "@playwright/test";
import { ACCOUNTS, LINKS, PASSWORD, PROMPTS, REFUSED_TOKEN, STORIES } from "./fixture";

const COOKIE = "hepta_web_session"; // HEPTA_COOKIE_SECURE=false in the tests

async function signIn(page: Page, email: string, password = PASSWORD): Promise<void> {
  await page.getByLabel("Email").fill(email);
  await page.getByLabel("Password").fill(password);
  await page.getByRole("button", { name: "Sign in" }).click();
}

function entry(page: Page, section: "Stories" | "Prompts", text: string) {
  return page
    .getByRole("region", { name: section })
    .getByRole("listitem")
    .filter({ has: page.getByText(text, { exact: true }) })
    .first();
}

test("without a session, /browse sends you to sign in", async ({ page }) => {
  await page.goto("/browse");
  await expect(page).toHaveURL(/\/login\?next=%2Fbrowse$/);
  await expect(page.getByRole("heading", { level: 1 })).toHaveText("Sign in");
});

test("signing in shows your stories and prompts with their links", async ({ page, context }) => {
  await page.goto("/browse");
  await signIn(page, ACCOUNTS.user.email);
  await expect(page).toHaveURL(/\/browse$/);
  await expect(page.getByRole("heading", { level: 1 })).toHaveText("Browse");

  for (const [section, entries] of [
    ["Stories", STORIES],
    ["Prompts", PROMPTS],
  ] as const) {
    // Top-level entries, in the core's order (newest edit first).
    await expect(page.getByRole("region", { name: section }).locator("article > p.entry-text")).toHaveText(
      entries.map((e) => e.text),
    );
    for (const e of entries) {
      const item = entry(page, section, e.text);
      await expect(item).toContainText(e.language);
      await expect(item).toContainText(e.updated_at.slice(0, 10));
      for (const tag of e.tags) await expect(item).toContainText(tag);
    }
  }

  // Each link under both of its ends, with its note; the link to a missing story is left out.
  const trip = entry(page, "Stories", STORIES[0].text);
  await expect(trip).toContainText(PROMPTS[0].text);
  await expect(trip).toContainText(LINKS[0].notes ?? "");
  const tripPrompt = entry(page, "Prompts", PROMPTS[0].text);
  await expect(tripPrompt).toContainText(STORIES[0].text);
  await expect(tripPrompt).toContainText(LINKS[0].notes ?? "");
  await expect(entry(page, "Prompts", PROMPTS[1].text)).toContainText(STORIES[1].text);
  await expect(page.getByText(LINKS[2].notes ?? "")).toHaveCount(0);

  // The session is in a cookie the page's scripts cannot read.
  const cookie = (await context.cookies()).find((c) => c.name === COOKIE);
  expect(cookie?.value).toBe(ACCOUNTS.user.token);
  expect(cookie?.httpOnly).toBe(true);
  expect(cookie?.sameSite).toBe("Lax");
  expect(await page.evaluate(() => document.cookie)).not.toContain(ACCOUNTS.user.token);
});

test("an account with nothing saved sees that, not an error", async ({ page }) => {
  await page.goto("/login");
  await signIn(page, ACCOUNTS.empty.email);
  await expect(page).toHaveURL(/\/browse$/);
  for (const section of ["Stories", "Prompts"]) {
    await expect(page.getByRole("region", { name: section })).toContainText("Nothing saved yet.");
  }
});

test("a wrong password keeps you on the sign-in page and sets no session", async ({ page, context }) => {
  await page.goto("/login?next=%2Fbrowse");
  await signIn(page, ACCOUNTS.user.email, "wrong password");
  await expect(page).toHaveURL(/\/login\?/);
  await expect(page.getByRole("main").getByRole("alert")).toHaveText("That email and password were not accepted.");
  expect((await context.cookies()).find((c) => c.name === COOKIE)).toBeUndefined();
  // next survives the retry.
  await signIn(page, ACCOUNTS.user.email);
  await expect(page).toHaveURL(/\/browse$/);
});

test("when sign-in is unavailable, the page says so and sets no session", async ({ page, context }) => {
  await page.goto("/login");
  await signIn(page, ACCOUNTS.down.email);
  await expect(page.getByRole("main").getByRole("alert")).toHaveText("Sign-in is not available right now. Try again later.");
  expect((await context.cookies()).find((c) => c.name === COOKIE)).toBeUndefined();
});

test("a session the core refuses sends you to sign in", async ({ page, context, baseURL }) => {
  await context.addCookies([{ name: COOKIE, value: REFUSED_TOKEN, url: baseURL, httpOnly: true }]);
  await page.goto("/browse");
  await expect(page).toHaveURL(/\/login\?next=%2Fbrowse$/);
});

// The core answering an error, answering off the contract's shape, and not answering at all
// (contracts/frontend.md, "Failure cases").
for (const [account, what] of [
  [ACCOUNTS.broken, "fails"],
  [ACCOUNTS.malformed, "answers off the contract"],
  [ACCOUNTS.unreachable, "cannot be reached"],
] as const) {
  test(`when the core ${what}, /browse shows an error and no entries`, async ({ page }) => {
    await page.goto("/login");
    await signIn(page, account.email);
    await expect(page).toHaveURL(/\/browse$/);
    await expect(page.getByRole("main").getByRole("alert")).toHaveText("Your entries could not be loaded. Try again later.");
    await expect(page.getByRole("region")).toHaveCount(0);
  });
}

test("signing out ends the session", async ({ page, context }) => {
  await page.goto("/login");
  await signIn(page, ACCOUNTS.user.email);
  await expect(page).toHaveURL(/\/browse$/);
  await page.getByRole("button", { name: "Sign out" }).click();
  await expect(page).toHaveURL(/\/login$/);
  expect((await context.cookies()).find((c) => c.name === COOKIE)).toBeUndefined();
  await page.goto("/browse");
  await expect(page).toHaveURL(/\/login\?next=%2Fbrowse$/);
});

// Each of these reads as another site to a browser: "//", a backslash, and a tab or a newline,
// which browsers drop when they parse a URL.
for (const next of ["//example.com", "/\\example.com", "/\t/example.com", "/\n/example.com", "https://example.com"]) {
  test(`after sign-in, ${JSON.stringify(next)} as next is not followed`, async ({ page }) => {
    await page.goto(`/login?next=${encodeURIComponent(next)}`);
    await signIn(page, ACCOUNTS.user.email);
    await expect(page).toHaveURL(/^http:\/\/127\.0\.0\.1:\d+\/browse$/);
  });
}

test("after sign-in, a path on this site as next is followed, query included", async ({ page }) => {
  await page.goto(`/login?next=${encodeURIComponent("/?from=login")}`);
  await signIn(page, ACCOUNTS.user.email);
  await expect(page).toHaveURL(/^http:\/\/127\.0\.0\.1:\d+\/\?from=login$/);
});

// Names every object has (Object.prototype's) are not messages.
for (const error of ["constructor", "__proto__", "toString"]) {
  test(`/login?error=${error} shows the form and no message`, async ({ page }) => {
    await page.goto(`/login?error=${error}`);
    await expect(page.getByRole("heading", { level: 1 })).toHaveText("Sign in");
    await expect(page.getByRole("main").getByRole("alert")).toHaveCount(0);
  });
}
