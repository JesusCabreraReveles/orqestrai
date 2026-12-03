# Security

## What OrqestrAI does on your machine

OrqestrAI orchestrates AI coding agents. Please understand these behaviors before you run it:

- **Agents execute code in your repositories.** The runner launches agent CLIs (Claude Code, Antigravity) with
  `--dangerously-skip-permissions` inside per-story git worktrees (`~/.orqestrai/worktrees`). An agent can read,
  write and run anything your user account can. Only register repositories you are comfortable exposing to an
  autonomous agent, and run the hub under a user account with the access you intend to grant.
- **Autonomy is off by default.** The runner daemon only dispatches work after you enable it in the UI. A circuit
  breaker, the blind QA audit and the Scrum Master integration gate limit what gets marked as done. Stories that pass
  QA and have no pending subtasks are moved to done automatically; you review the increment in the Sprint Review.
- **The runner itself never pushes.** Agents are instructed not to push, merge or switch branches, but that rule
  lives in their prompt: an agent running with full permissions could still try. If that matters, run the hub with
  git credentials that cannot push to your remotes.
- **Credentials are encrypted at rest** (AES-256-GCM) with a master key from `ORQESTRAI_MASTER_KEY` or a generated
  `~/.orqestrai/master.key` (mode `0600`). Protect that file and back it up: without it, stored credentials cannot be
  decrypted.

## Network exposure

- The hub listens on `127.0.0.1` by default.
- Listening on any other interface requires at least one user account or `ORQESTRAI_API_TOKEN`.
- Once a user exists, every `/api/*` request must carry a session cookie (HttpOnly, SameSite=Strict), a personal API
  token or the install token. Passwords are hashed with Argon2id; session and API tokens are stored only as SHA-256.
- Each request is checked against the caller's role (viewer, member, product owner, admin). Browser sessions reject
  cross-origin mutations. Repeated failed logins are delayed (up to 15 minutes).
- The install token `ORQESTRAI_API_TOKEN` grants admin access as the owner. Treat it as a password or remove it.
- `ORQESTRAI_ALLOW_UNAUTHENTICATED=1` disables that check. Do not use it on a shared network.
- Set `GITHUB_WEBHOOK_SECRET` if you expose the GitHub webhook endpoint; it validates the `X-Hub-Signature-256` HMAC.
- The hub serves plain HTTP. If you expose it beyond your LAN, put it behind a TLS reverse proxy.
- CORS is closed by default; allow specific origins with `ORQESTRAI_CORS_ORIGINS`.

## Reporting a vulnerability

Please **do not open a public issue** for security problems.

Report them privately through GitHub: open the repository's **Security** tab and choose
**Report a vulnerability**. Include the version or commit, steps to reproduce, and the impact you observed.

You should get an initial response within 7 days. Once a fix is available we will publish an advisory and credit you
unless you prefer to stay anonymous.

## Supported versions

Only the latest release on the default branch receives security fixes.
