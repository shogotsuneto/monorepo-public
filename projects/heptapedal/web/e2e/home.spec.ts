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

  const origin = new URL(baseURL ?? "").origin;
  expect(requests.filter((url) => new URL(url).origin !== origin)).toEqual([]);
});
