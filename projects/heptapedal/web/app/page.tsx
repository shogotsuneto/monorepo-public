// The placeholder page (specs/017-heptapedal-nextjs-scaffold): the heading, and the navigation the
// features fill as they come (browse: specs/019-heptapedal-web-browse; to come: flashcards, audio
// playback, repeat-sentence practice).
import Link from "next/link";

export default function Home() {
  return (
    <>
      <header className="border-b border-slate-200">
        <nav aria-label="Main" className="mx-auto flex max-w-3xl gap-4 px-6 py-3 text-sm">
          <Link href="/browse">Browse</Link>
        </nav>
      </header>
      <main className="mx-auto max-w-3xl px-6 py-12">
        <h1 className="text-3xl font-semibold tracking-tight">Heptapedal</h1>
      </main>
    </>
  );
}
