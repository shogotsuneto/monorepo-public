"use server";
// Sign-out: removes the session cookie from this browser. Like the Leptos UI's sign-out, it does not
// revoke the token at Supabase (specs/019-heptapedal-web-browse/spec.md, FR-010).
import { redirect } from "next/navigation";
import { clearSession } from "../../lib/session";

export async function signOut(): Promise<void> {
  await clearSession();
  redirect("/login");
}
