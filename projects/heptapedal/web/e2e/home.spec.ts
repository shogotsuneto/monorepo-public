// The placeholder page (specs/017-heptapedal-nextjs-scaffold/contracts/targets.md, "The page").
import { expect, test } from "@playwright/test";

test("the home page shows the heading and the navigation", async ({ page, baseURL }) => {
  // Every request the page makes, to check that none leaves the app's own origin.
  const requests: string[] = [];
  page.on("request", (request) => requests.push(request.url()));

  const response = await page.goto("/");
  expect(response?.status()).toBe(200);

  await expect(page).toHaveTitle("Heptapedal");
  await expect(page.getByRole("heading", { level: 1 })).toHaveText("Heptapedal");
  await expect(page.getByRole("navigation")).toHaveCount(1);
  await expect(page.getByRole("navigation")).toHaveAccessibleName(/.+/);
  // Links only to "/" and to the pages that exist: each feature adds its link with its own tests
  // (/browse: specs/019-heptapedal-web-browse).
  const links = page.getByRole("navigation").getByRole("link");
  for (const href of await links.evaluateAll((all) => all.map((a) => a.getAttribute("href")))) {
    expect(["/", "/browse"]).toContain(href);
  }
  await expect(page.getByRole("navigation").getByRole("link", { name: "Browse" })).toHaveAttribute(
    "href",
    "/browse",
  );

  const origin = new URL(baseURL ?? "").origin;
  expect(requests.filter((url) => new URL(url).origin !== origin)).toEqual([]);
});
