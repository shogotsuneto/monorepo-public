// A stand-in for the core's GET /v1/browse in the browser tests
// (specs/019-heptapedal-web-browse/contracts/core-api.md).
import { ACCOUNTS, LINKS, PROMPTS, STORIES } from "./fixture";
import { json, listen, type Running } from "./listen";

export function startFakeCore(): Promise<Running> {
  return listen((req, res) => {
    if (req.method !== "GET" || req.url !== "/v1/browse") {
      return json(res, 404, { error: "not_found" });
    }
    const token = req.headers.authorization?.match(/^Bearer (.+)$/)?.[1];
    switch (token) {
      case ACCOUNTS.user.token:
        return json(res, 200, { stories: STORIES, prompts: PROMPTS, links: LINKS });
      case ACCOUNTS.empty.token:
        return json(res, 200, { stories: [], prompts: [], links: [] });
      case ACCOUNTS.broken.token:
        return json(res, 500, { error: "internal" });
      default:
        res.setHeader("www-authenticate", "Bearer");
        return json(res, 401, { error: "unauthorized" });
    }
  });
}
