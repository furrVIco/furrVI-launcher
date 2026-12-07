# FurrVI accounts (Supabase)

The launcher requires an account. After the splash, anyone not signed in gets the sign-in screen (`src/pages/Auth.tsx`)
instead of setup and the launcher. Creating an account needs both **Terms of Service** and **Privacy Policy** ticked
(`src/legal/*.md`). The session stays on the PC, so people sign in once.

| Piece | Where |
| --- | --- |
| Client and key checks | `src/lib/supabase.ts` |
| Account state (sign in, sign up, codes, terms, sign out) | `src/stores/auth.ts` |
| The gate | `src/App.tsx` (`gated`), started in `src/main.tsx` |
| Screens | `src/pages/Auth.tsx`, `src/components/settings/Account.tsx` (Settings → Account) |
| Documents and their versions | `src/legal/terms.md`, `src/legal/privacy.md`, `src/lib/legal.ts` |
| Database | `supabase/migrations/20261206000000_profiles.sql` |
| Leak check | `scripts/check-secrets.mjs` |

## 1. Set up the Supabase project (once)

1. Create a project at supabase.com and pick a region near your players.
2. In the **SQL editor**, run `supabase/migrations/20261206000000_profiles.sql`. It creates `profiles`, turns on RLS and adds the sign-up and terms triggers.
3. Under **Authentication → Sign In / Providers → Email**, keep **Confirm email** on.
4. Under **Authentication → Emails**, switch both templates to codes. The launcher has no web page for links, so users type a 6-digit code instead:
   - **Confirm signup**: replace the link with `Your FurrVI code: {{ .Token }}`
   - **Reset password**: replace the link with `Your FurrVI password reset code: {{ .Token }}`
5. Under **Authentication → Emails → SMTP**, set up custom SMTP (Resend, Postmark, SES…). The built-in sender only mails your own team and is heavily rate-limited, so real players never get their codes without it.
6. Recommended before release:
   - **Authentication → Attack Protection**: turn on CAPTCHA (Turnstile or hCaptcha). The launcher then needs its `captchaToken`; that's a follow-up.
   - Turn on leaked-password protection.
   - Set a minimum password length of 8 (the launcher already asks for 8).
7. Copy the **Project URL** and the **publishable key** from **Project Settings → API Keys**.

## 2. Local development

```powershell
Copy-Item .env.example .env.local   # then put in the two values
npm run dev                         # or npx tauri dev
```

`.env.local` is gitignored, and so is every `.env.*` except `.env.example`.

A build without the values doesn't crash. It shows "Sign-in unavailable", and that build can't be used.

## 3. What is secret and what isn't

**Public on purpose: fine in the exe, the setup and the web preview.**
- `VITE_SUPABASE_URL`
- `VITE_SUPABASE_PUBLISHABLE_KEY` (or the legacy anon key)

Anyone can pull these out of the exe; that's how Supabase is designed. What protects the data is **Row Level Security**:
- Every table the launcher can reach must have RLS on, with policies limited to `auth.uid()`.
- `profiles` can only be read by its owner, and only the triggers write to it.
- Before adding a table, write its policies. A table without RLS is open to anyone holding the public key.

They're kept out of git anyway (`.env.local`). That way forks and third-party builds of the public source (the "VILauncher" kind) don't point at your project by accident.

**Never in the launcher, the repo or any release:**
- the **secret key** (`sb_secret_…`) or the legacy **service_role** key: it bypasses RLS and gives full access
- the database password and connection string
- SMTP credentials, the JWT secret, CAPTCHA secret keys
- GitHub tokens (`gh auth token`)

Two guards back this up:
- `src/lib/supabase.ts` refuses to start if a secret or service_role key was built in.
- `scripts/check-secrets.mjs` scans build output for these (see below).

If something needs privileges, such as deleting an account, moderation, or anything that writes other users' data:
- Put it in a **Supabase Edge Function**.
- The launcher calls it with the user's own session (`supabase.functions.invoke`).
- The function checks the user and uses the secret key from `supabase secrets set …`, which stays on Supabase's servers.

## 4. Building releases without leaking

Release builds come from a clean worktree (`launcher-wt<ver>`), and `.env.local` isn't in a fresh worktree. Give the build its two values in one of two ways:

- **Option A:** keep them in a file outside every repo, e.g. `FurrVI\release\launcher.env` (same two lines; it holds no secrets, but keep it out of git anyway). Copy it into the worktree as `.env.production.local` before `npx tauri build`.
- **Option B:** set them in the shell for that build only:

```powershell
$env:VITE_SUPABASE_URL = "https://<ref>.supabase.co"
$env:VITE_SUPABASE_PUBLISHABLE_KEY = "sb_publishable_..."
npx tauri build
```

Then, before uploading anything:

```powershell
node scripts/check-secrets.mjs dist src-tauri/target/release/furrvi-launcher.exe
```

Also check the build has the URL. Without it, players are locked out:

```powershell
Select-String -Path dist/assets/*.js -Pattern "supabase.co" -List
```

**Source:**
- The public repo and the GPL source zips carry only `.env.example`.
- Before a push, `git status` must not show any `.env*` file.
- To check history for leaks, run `gitleaks detect` (or `node scripts/check-secrets.mjs .`).

**Rust side:**
- Never bake secrets in with `env!()` / `option_env!()`.
- Keep the existing `--remap-path-prefix` flags so your user path stays out of the exe.

If a secret ever leaks, rotate it in the Supabase dashboard straight away (API Keys → roll the secret key; Database → reset the password). Deleting the commit isn't enough.

## 5. Changing the documents

1. Edit `src/legal/terms.md` or `privacy.md`.
2. Bump `TERMS_VERSION` or `PRIVACY_VERSION` in `src/lib/legal.ts`.

On the next start, signed-in users get "Our terms have changed" and must accept again. The new versions are copied into `profiles`, and the time is set by the server.

The current texts are drafts written for FurrVI. Have them reviewed before relying on them, especially for players in the EU or UK (GDPR) and for age rules.

## 6. Where the session lives

supabase-js keeps the session (access and refresh token) in the webview's local storage under `furrvi-auth`. WebView2 stores that in the launcher's profile folder (`%LOCALAPPDATA%\com.furrvi.launcher`) and keeps it across restarts and updates. Tokens refresh by themselves. Settings → Account → Sign out removes them from the PC.

A possible later hardening: move the tokens into Windows Credential Manager. That means a Tauri command using the `keyring` crate, passed as the client's `auth.storage`.
