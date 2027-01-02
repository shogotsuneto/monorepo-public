// The client for the core's GET /v1/browse, called from the frontend's server with the user's
// access token (specs/019-heptapedal-web-browse/contracts/core-api.md). Server code only: importing
// it from client code fails the build.
import "server-only";
import type { Settings } from "./settings";

// How long /browse waits for the core before showing its error.
const CORE_TIMEOUT_MS = 10_000;

export type Entry = {
  id: string;
  text: string;
  tags: string[];
  language: string;
  updated_at: string;
};

export type Link = { prompt_id: string; story_id: string; notes: string | null };

export type BrowseData = { stories: Entry[]; prompts: Entry[]; links: Link[] };

export type BrowseResult =
  | { kind: "ok"; data: BrowseData }
  // The core refused the token: the session is over.
  | { kind: "unauthorized" }
  | { kind: "failed" };

export async function fetchBrowse(settings: Settings, token: string): Promise<BrowseResult> {
  let response: Response;
  try {
    response = await fetch(`${settings.coreUrl}/v1/browse`, {
      headers: { authorization: `Bearer ${token}`, accept: "application/json" },
      cache: "no-store",
      signal: AbortSignal.timeout(CORE_TIMEOUT_MS),
    });
  } catch (e) {
    console.error(`core: not reachable or too slow: ${(e as Error).message}`);
    return { kind: "failed" };
  }
  if (response.status === 401) return { kind: "unauthorized" };
  if (!response.ok) {
    console.error(`core: GET /v1/browse answered ${response.status}`);
    return { kind: "failed" };
  }
  try {
    const data = parseBrowse(await response.json());
    if (data) return { kind: "ok", data };
  } catch {
    // Not JSON: reported below.
  }
  console.error("core: GET /v1/browse answered something that is not the contract's shape");
  return { kind: "failed" };
}

// The body, if it has the contract's shape. Fields the contract may add later are dropped.
function parseBrowse(body: unknown): BrowseData | null {
  if (!isObject(body)) return null;
  const { stories, prompts, links } = body;
  if (!Array.isArray(stories) || !Array.isArray(prompts) || !Array.isArray(links)) return null;
  if (!stories.every(isEntry) || !prompts.every(isEntry) || !links.every(isLink)) return null;
  return {
    stories: stories.map(pickEntry),
    prompts: prompts.map(pickEntry),
    links: links.map((l) => ({ prompt_id: l.prompt_id, story_id: l.story_id, notes: l.notes })),
  };
}

function isObject(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

function isEntry(value: unknown): value is Entry {
  return (
    isObject(value) &&
    typeof value.id === "string" &&
    typeof value.text === "string" &&
    Array.isArray(value.tags) &&
    value.tags.every((t) => typeof t === "string") &&
    typeof value.language === "string" &&
    typeof value.updated_at === "string"
  );
}

function isLink(value: unknown): value is Link {
  return (
    isObject(value) &&
    typeof value.prompt_id === "string" &&
    typeof value.story_id === "string" &&
    (value.notes === null || typeof value.notes === "string")
  );
}

function pickEntry(e: Entry): Entry {
  return { id: e.id, text: e.text, tags: e.tags, language: e.language, updated_at: e.updated_at };
}
