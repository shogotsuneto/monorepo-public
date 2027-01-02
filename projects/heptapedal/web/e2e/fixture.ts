// What the browser tests' stand-ins for Supabase and the core know: made-up accounts, tokens and
// entries, never real ones (specs/019-heptapedal-web-browse/research.md, R8). The entries follow
// the core's contract (contracts/core-api.md there).

export const PUBLISHABLE_KEY = "sb_publishable_test";
export const PASSWORD = "correct horse battery staple";

// Each account signs in with PASSWORD and gets its token.
export const ACCOUNTS = {
  // Has the entries below.
  user: { email: "user@example.com", token: "token-user" },
  // Has nothing saved.
  empty: { email: "empty@example.com", token: "token-empty" },
  // Signs in, but the core fails for its token.
  broken: { email: "broken@example.com", token: "token-broken" },
  // Signs in, but the core answers its token with a body that is not the contract's shape.
  malformed: { email: "malformed@example.com", token: "token-malformed" },
  // Signs in, but the core drops the connection for its token, as a core that cannot be reached.
  unreachable: { email: "unreachable@example.com", token: "token-unreachable" },
  // Supabase fails when this one signs in.
  down: { email: "down@example.com", token: "" },
} as const;

// A token the core refuses, as it would an expired one.
export const REFUSED_TOKEN = "token-expired";

// Lifetime of the issued tokens, in seconds (Supabase's default).
export const EXPIRES_IN = 3600;

export type Entry = {
  id: string;
  text: string;
  tags: string[];
  language: string;
  updated_at: string;
};

export type Link = { prompt_id: string; story_id: string; notes: string | null };

export const STORIES: Entry[] = [
  {
    id: "5a0e4a3e-0b5b-4d7e-9f0c-1a2b3c4d5e01",
    text: "熊野古道を一人で歩いた三日間の話",
    tags: ["travel", "japan"],
    language: "ja",
    updated_at: "2026-12-30T09:15:02Z",
  },
  {
    id: "5a0e4a3e-0b5b-4d7e-9f0c-1a2b3c4d5e02",
    text: "The launch that failed, and what the team changed afterwards",
    tags: ["work"],
    language: "en",
    updated_at: "2026-11-02T23:59:59Z",
  },
];

export const PROMPTS: Entry[] = [
  {
    id: "7c1f5b4f-1c6c-4e8f-8a1d-2b3c4d5e6f01",
    text: "Describe a memorable trip.",
    tags: [],
    language: "en",
    updated_at: "2026-12-29T00:00:00Z",
  },
  {
    id: "7c1f5b4f-1c6c-4e8f-8a1d-2b3c4d5e6f02",
    text: "困難を乗り越えた経験を話してください。",
    tags: ["challenge"],
    language: "ja",
    updated_at: "2026-10-01T12:00:00Z",
  },
];

// A story that is not in the lists (beyond the limit, or removed in between).
export const MISSING_STORY = "5a0e4a3e-0b5b-4d7e-9f0c-1a2b3c4d5eff";

export const LINKS: Link[] = [
  { prompt_id: PROMPTS[0].id, story_id: STORIES[0].id, notes: "Use the one-minute version" },
  { prompt_id: PROMPTS[1].id, story_id: STORIES[1].id, notes: null },
  { prompt_id: PROMPTS[1].id, story_id: MISSING_STORY, notes: "A story that is gone" },
];
