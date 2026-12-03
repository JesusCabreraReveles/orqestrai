# Contributing to OrqestrAI

Thanks for your interest in improving OrqestrAI.

## Before you start

- For anything larger than a small fix, open an issue first so we can agree on the approach.
- Security problems go through private reporting, not issues. See [SECURITY.md](SECURITY.md).

## Development setup

Requirements: Rust 1.85+ (edition 2024), Node.js 20+, git and `sqlite3` (optional, for inspecting the DB).

```bash
make build          # frontend (frontend/dist) + release binary (target/release/orqestrai)
make dev-backend    # hub on http://127.0.0.1:3000
make dev-frontend   # UI with hot reload on http://localhost:5173 (proxies /api to :3000)
make test           # Rust tests, without calling real agent CLIs
```

Use a throwaway database while developing so you never touch a real one:

```bash
cargo run -- serve --db "sqlite:///tmp/orqestrai-dev.db?mode=rwc"
```

## Rules for changes

- **Never edit a migration that has already been released.** sqlx stores a checksum for each applied migration and
  the hub refuses to start if one changes. Schema changes always go in a new file in `migrations/`.
- Keep the single-binary design: no new runtime services (databases, queues, containers).
- Add or update tests for behavior you change. `make test` must pass.
- Keep commits focused and use [Conventional Commits](https://www.conventionalcommits.org/) (`feat:`, `fix:`,
  `docs:`...).
- The UI and most docs are in Spanish; English or Spanish are both fine in issues and pull requests.

## Pull requests

1. Fork the repository and create a branch from `main`.
2. Make your change with tests.
3. Run `make test` and `npm run build` (in `frontend/`).
4. Open the pull request describing what changed, why, and how you tested it.

## License of contributions

OrqestrAI is distributed under the [Functional Source License 1.1 (FSL-1.1-ALv2)](LICENSE.md). By submitting a
contribution you agree that it is licensed under the same terms as the project, and that the copyright holder of
OrqestrAI (currently the maintainer, or any successor such as a company that takes over the project) may also
include it in other editions of OrqestrAI, including commercial ones, and relicense it as part of them.
