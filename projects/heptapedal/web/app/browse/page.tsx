// Everything the signed-in user has saved, as the Leptos /browse shows it, fetched by this server
// from the core's /v1/browse (specs/019-heptapedal-web-browse/research.md, R5;
// contracts/frontend.md, "Pages"). The browser never calls the core.
import type { Metadata } from "next";
import { redirect } from "next/navigation";
import { type BrowseData, type Entry, fetchBrowse } from "../../lib/core";
import { readSession } from "../../lib/session";
import { readSettings } from "../../lib/settings";
import { signOut } from "./actions";

export const metadata: Metadata = { title: "Browse · Heptapedal" };

const SIGN_IN = "/login?next=%2Fbrowse";

export default async function Browse() {
  const token = await readSession();
  if (!token) redirect(SIGN_IN);

  const settings = readSettings();
  const result = settings ? await fetchBrowse(settings, token) : ({ kind: "failed" } as const);
  // A refused token (expired, or keys rotated): sign in again, which replaces the cookie.
  if (result.kind === "unauthorized") redirect(SIGN_IN);

  return (
    <main className="mx-auto max-w-3xl px-6 py-12">
      <div className="flex items-baseline justify-between">
        <h1 className="text-3xl font-semibold tracking-tight">Browse</h1>
        <form action={signOut}>
          <button type="submit" className="text-sm text-slate-600 underline">
            Sign out
          </button>
        </form>
      </div>
      {result.kind === "ok" ? (
        <Lists data={result.data} />
      ) : (
        <p role="alert" className="mt-6 rounded border border-red-200 bg-red-50 px-3 py-2 text-sm text-red-800">
          Your entries could not be loaded. Try again later.
        </p>
      )}
    </main>
  );
}

// A linked entry, seen from the other end: its text and the link's note.
type Counterpart = { entry: Entry; notes: string | null };

function Lists({ data }: { data: BrowseData }) {
  const stories = new Map(data.stories.map((s) => [s.id, s]));
  const prompts = new Map(data.prompts.map((p) => [p.id, p]));
  const forStory = new Map<string, Counterpart[]>();
  const forPrompt = new Map<string, Counterpart[]>();
  // A link with an end missing from the lists is left out.
  for (const link of data.links) {
    const story = stories.get(link.story_id);
    const prompt = prompts.get(link.prompt_id);
    if (!story || !prompt) continue;
    push(forStory, story.id, { entry: prompt, notes: link.notes });
    push(forPrompt, prompt.id, { entry: story, notes: link.notes });
  }
  return (
    <>
      <Section title="Stories" entries={data.stories} linked={forStory} linkedLabel="Answers" />
      <Section title="Prompts" entries={data.prompts} linked={forPrompt} linkedLabel="Answered by" />
    </>
  );
}

function push(map: Map<string, Counterpart[]>, id: string, value: Counterpart): void {
  const list = map.get(id);
  if (list) list.push(value);
  else map.set(id, [value]);
}

function Section(props: {
  title: string;
  entries: Entry[];
  linked: Map<string, Counterpart[]>;
  linkedLabel: string;
}) {
  const id = `section-${props.title.toLowerCase()}`;
  return (
    <section aria-labelledby={id} className="mt-10">
      <h2 id={id} className="text-xl font-semibold">
        {props.title}
      </h2>
      {props.entries.length === 0 ? (
        <p className="mt-3 text-sm text-slate-600">Nothing saved yet.</p>
      ) : (
        <ul className="mt-3 flex flex-col gap-3">
          {props.entries.map((e) => (
            <li key={e.id} className="rounded border border-slate-200 px-4 py-3">
              <article>
                <p className="entry-text whitespace-pre-wrap">{e.text}</p>
                <p className="mt-2 flex flex-wrap gap-2 text-xs text-slate-600">
                  <span>{e.language}</span>
                  {/* The date part, in UTC, as the Leptos page shows it. */}
                  <time dateTime={e.updated_at}>{e.updated_at.slice(0, 10)}</time>
                  {e.tags.map((tag) => (
                    <span key={tag} className="rounded bg-slate-100 px-1.5">
                      {tag}
                    </span>
                  ))}
                </p>
                <Linked label={props.linkedLabel} items={props.linked.get(e.id) ?? []} />
              </article>
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}

function Linked({ label, items }: { label: string; items: Counterpart[] }) {
  if (items.length === 0) return null;
  return (
    <div className="mt-2 text-sm">
      <span className="text-slate-600">{label}:</span>
      <ul className="ml-4 list-disc">
        {items.map(({ entry, notes }) => (
          <li key={entry.id}>
            {entry.text}
            {notes && <span className="text-slate-600"> — {notes}</span>}
          </li>
        ))}
      </ul>
    </div>
  );
}
