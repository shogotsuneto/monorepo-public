// The sign-in page (specs/019-heptapedal-web-browse/contracts/frontend.md, "Pages"). A plain form:
// it works without JavaScript in the browser, posting to the server action.
import type { Metadata } from "next";
import { signIn } from "./actions";

export const metadata: Metadata = { title: "Sign in · Heptapedal" };

const MESSAGES: Record<string, string> = {
  credentials: "That email and password were not accepted.",
  unavailable: "Sign-in is not available right now. Try again later.",
};

type Props = { searchParams: Promise<{ error?: string; next?: string }> };

export default async function Login({ searchParams }: Props) {
  const { error, next } = await searchParams;
  // Own keys only: a name every object has ("constructor", "__proto__") is not a message.
  const message = error && Object.hasOwn(MESSAGES, error) ? MESSAGES[error] : undefined;
  return (
    <main className="mx-auto max-w-sm px-6 py-12">
      <h1 className="text-2xl font-semibold tracking-tight">Sign in</h1>
      {message && (
        <p role="alert" className="mt-4 rounded border border-red-200 bg-red-50 px-3 py-2 text-sm text-red-800">
          {message}
        </p>
      )}
      <form action={signIn} className="mt-6 flex flex-col gap-4">
        {next && <input type="hidden" name="next" value={next} />}
        <label className="flex flex-col gap-1 text-sm">
          Email
          <input
            name="email"
            type="email"
            autoComplete="email"
            required
            className="rounded border border-slate-300 px-3 py-2"
          />
        </label>
        <label className="flex flex-col gap-1 text-sm">
          Password
          <input
            name="password"
            type="password"
            autoComplete="current-password"
            required
            className="rounded border border-slate-300 px-3 py-2"
          />
        </label>
        <button type="submit" className="rounded bg-slate-900 px-4 py-2 text-sm font-medium text-white">
          Sign in
        </button>
      </form>
    </main>
  );
}
