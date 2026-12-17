# Supabase email templates

Production-ready copy for the Supabase Auth emails Heptapedal depends on. Paste
each **Subject** and **Body** verbatim into the matching template in the Supabase
dashboard (**Authentication → Emails → Templates**), then save.

These are the source of truth — edit them here and re-paste, so the wording stays
versioned with the code rather than living only in the dashboard.

The bodies use Supabase's Go template variables (`{{ .RedirectTo }}`,
`{{ .TokenHash }}`, …); leave them as-is.

Each link is `{{ .RedirectTo }}` + a fixed path (`/set-password`,
`/reset-password`). `{{ .RedirectTo }}` is the **origin** the link comes back to:

- Normally it's the project **Site URL** (**Authentication → URL Configuration**)
  — GoTrue uses that when the server sends no `redirect_to`. So a production
  deployment served at the Site URL needs no extra config: set the Site URL to
  your origin and the links point there.
- For **local dev** (or the Kind stack) the server overrides it by sending a
  `redirect_to` — its `HEPTA_EMAIL_REDIRECT_BASE` (see `.envrc.example`), e.g.
  `http://127.0.0.1:3000` — so the links come back to the dev server without
  touching the (production) Site URL. GoTrue only honours a `redirect_to` that is
  in the **Redirect URLs** allowlist, so add that origin there
  (`http://127.0.0.1:3000`); an unlisted value is silently dropped and falls back
  to the Site URL.

> **If a local link falls back to the Site URL, check the allowlist entry's
> exact form.** Supabase's redirect-URL matching is sensitive to the trailing
> slash (and to `*` / `**` wildcards, which don't cross `/`), and we haven't
> pinned down the exact form it wants here — adding both `http://127.0.0.1:3000`
> and `http://127.0.0.1:3000/` is a safe way to cover it. See the
> [Redirect URLs docs](https://supabase.com/docs/guides/auth/redirect-urls).

> **No trailing slash on the *values* (`HEPTA_EMAIL_REDIRECT_BASE`, **Site
> URL**).** This is separate from the allowlist above: the template joins origin
> + path with `/` (`{{ .RedirectTo }}/set-password`), and `{{ .RedirectTo }}`
> expands to the value as sent, so a trailing slash there would double into
> `…//set-password`. The server trims one off `HEPTA_EMAIL_REDIRECT_BASE`; keep
> the **Site URL** slash-free too (`https://heptapedal.example.com`, not
> `….com/`).

Both flows are the **same email-ownership-proof shape** (issue #35): the link
carries a single-use `token_hash` that a server route verifies. Sign up uses the
**Confirm signup** template; password reset uses the **Reset Password** template.

> **The `type` in each link must match the GoTrue verify call the server makes.**
> Reset uses `type=recovery`; sign-up uses `type=signup`. Sign up goes through
> GoTrue `/auth/v1/otp` with `create_user: true`, which — for a brand-new
> address — provisions the user and sends the **Confirm signup** email (verified
> as `type=signup`), *not* the Magic Link email. (This was confirmed against the
> live project; if a future GoTrue version changes it, align the template's
> `type=` with the constant in `signup_complete`,
> `crates/server/src/auth/password.rs`.)

---

## Confirm signup

Template: **Authentication → Emails → Templates → Confirm signup**.

> Why a custom template: sign up is email-first and handled entirely
> server-side (no client JS), so the link must carry the `token_hash` as a query
> parameter that the `/set-password` route reads (then confirms the account and
> sets the chosen password). Supabase's default template sends a
> `{{ .ConfirmationURL }}` the server can't read as a `token_hash` — replace it
> with the body below.

**Subject**

```
Finish creating your Heptapedal account
```

**Body**

```html
<h2>Confirm your email</h2>

<p>Follow this link to confirm your address and finish creating your Heptapedal account.</p>

<p>
  <a href="{{ .RedirectTo }}/set-password?token_hash={{ .TokenHash }}&type=signup">
    Confirm and choose a password
  </a>
</p>

<p>
  This link can only be used once and expires after a short time. If you didn't
  try to create an account, you can safely ignore this email.
</p>
```

---

## Reset Password

Template: **Authentication → Emails → Templates → Reset Password**.

> Why a custom template: the reset flow is handled entirely server-side (no
> client JS), so the link must carry the recovery `token_hash` as a query
> parameter that the `/reset-password` route reads. Supabase's default template
> instead sends a URL-fragment token, which the server can't see — so the
> default must be replaced with the body below.

**Subject**

```
Reset your Heptapedal password
```

**Body**

```html
<h2>Reset your password</h2>

<p>We received a request to reset the password for your Heptapedal account.</p>

<p>
  <a href="{{ .RedirectTo }}/reset-password?token_hash={{ .TokenHash }}&type=recovery">
    Choose a new password
  </a>
</p>

<p>
  This link can only be used once and expires after a short time. If you didn't
  request a password reset, you can safely ignore this email — your password
  won't change.
</p>
```
