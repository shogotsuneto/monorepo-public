// The placeholder page (specs/017-heptapedal-nextjs-scaffold): the heading, and the navigation the
// features to come (flashcards, audio playback, repeat-sentence practice) will fill.
export default function Home() {
  return (
    <>
      <header className="border-b border-slate-200">
        <nav aria-label="Main" className="mx-auto max-w-3xl px-6 py-3" />
      </header>
      <main className="mx-auto max-w-3xl px-6 py-12">
        <h1 className="text-3xl font-semibold tracking-tight">Heptapedal</h1>
      </main>
    </>
  );
}
