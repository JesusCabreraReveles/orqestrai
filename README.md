# OrqestrAI

**A self-hosted engineering hub where a team of AI agents works in Scrum, supervised by you as the Product Owner.**

[Leer en español](README.es.md)

OrqestrAI gives persistent AI agents (Scrum Master, Architect, Tech Lead, Developers, QA) a shared workspace with a
real process: a backlog, sprints, acceptance criteria, blind QA audits and a human review gate. It ships as a single
Rust binary with an embedded web UI and a SQLite database, light enough for a Raspberry Pi.

> **Status:** early (v0.1). Expect rough edges and breaking changes. The UI and most documentation are in Spanish.

## Why

Most multi-agent setups run open-ended chat loops: they burn tokens, lose context and decide too much on their own.
OrqestrAI takes the opposite approach:

- **Deterministic orchestration.** A state machine on SQLite decides what runs next; the LLM personas participate,
  they do not run the workflow.
- **You stay in charge.** You own the backlog, the sprint scope and the budget. Agents implement; you evaluate each
  increment in the Sprint Review and can send any story back with an observation. Autonomy is off until you switch
  it on.
- **Verification over generation.** Every story is audited by an independent QA agent with no conversation history
  ("Elephant & Goldfish" model) and passes a Scrum Master integration gate before it is marked done.
- **Cost visibility.** Story points and token cost are tracked side by side, per story, agent and sprint.

## Features

- **Scrum board**: backlog, epics, sprints with capacity and velocity, drag & drop, story dependencies.
- **Agent team**: role catalog with rules and allowed tools, versioned agent definitions (Agent Studio), a
  conversational Agent Factory and capability matching.
- **Refinement Studio**: agents discuss and draft stories with acceptance criteria before the sprint starts.
- **Autonomous runner**: dispatches ready stories to agent CLIs in isolated per-story git worktrees, with leases,
  a circuit breaker and heartbeat monitoring.
- **Quality gates**: blind QA audit, Scrum Master integration gate and a Sprint Review where you evaluate the
  increment, with your observations turned into tracked work and visible until an agent fixes them.
- **Invariants**: project rules agents must never break. The Architect agent can propose them, only you activate
  them, and the QA audit rejects stories that break critical ones.
- **Evidence-based retrospective**: each sprint's first-pass QA rate, rework by cause, turns per role with their
  model and rules version, and a comparison with earlier sprints, calculated without an LLM. Role rules are
  versioned, so you can see what changed and roll it back.
- **FinOps**: token and cost tracking with per-model pricing.
- **MCP server** over stdio and HTTP (JSON-RPC 2.0) with 40+ tools, so external agents (Claude Code, Cursor,
  Antigravity, others) can read and update the board.
- **Single binary**: Axum + SQLite (WAL) + Svelte 5 UI embedded with `rust-embed`. Several themes, light and dark.

## Screenshots

Captured from a demo installation with fictional data (`scripts/seed_demo.py`).

**Sprint Board**: live board with tasks, agent assignment, token use and cost per story.
![Sprint Board](docs/screenshots/01-sprint-board.jpg)

**Sprint Planning**: the Tech Lead agent breaks each story into tasks; acceptance criteria and dependencies in one place.
![Sprint Planning](docs/screenshots/02-sprint-planning.jpg)

**Refinement Studio**: the Product Owner and the agents discuss a story and draft it with acceptance criteria.
![Refinement Studio](docs/screenshots/03-refinement-studio.jpg)

**Sprint Review**: the PO validates product capabilities, not code, with how-to-test steps for each one.
![Sprint Review](docs/screenshots/04-sprint-review.jpg)

**Engineering metrics**: cumulative flow, cycle time, burndown, quality funnel and per-agent activity, computed from recorded data.
![Engineering metrics](docs/screenshots/05-engineering-metrics.jpg)

**Project invariants**: rules agents must never break. The Architect proposes, the PO activates; QA rejects violations.
![Project invariants](docs/screenshots/06-invariants.jpg)

**A story's journey**: the same story moves from Ready to In Progress, QA and Review as the agents complete their tasks.
![A story moving across the board](docs/screenshots/08-story-journey.jpg)

**Themes**: eight light and dark themes. From left to right and top to bottom: Deep Dark, Midnight Black, Nordic Slate, Warm Sand, Clean Studio, DevOps Studio, Scrum Master and Agile Canvas.
![The Sprint Board in all eight themes](docs/screenshots/07-themes.jpg)

## Requirements

- Rust 1.85 or newer (edition 2024)
- Node.js 20 or newer (only to build the UI)
- git
- To run agents: an agent CLI on your `PATH`, currently [Claude Code](https://docs.claude.com/en/docs/claude-code)
  (`claude`) or Antigravity (`agy`). Without one, the runner falls back to a simulated executor and logs a warning.

## Quick start

**Prebuilt binary** (macOS and Linux, x86_64 and ARM64 including Raspberry Pi OS 64-bit): download the archive for
your platform from the [Releases](../../releases) page, extract it and run `./orqestrai serve`. The macOS binaries are
not notarized yet: if macOS blocks it, run `xattr -d com.apple.quarantine orqestrai` once.

**From source:**

```bash
git clone https://github.com/JesusCabreraReveles/orqestrai.git
cd orqestrai
make build
./target/release/orqestrai serve
```

Open <http://localhost:3000>. On first start OrqestrAI creates `orqestrai.db` in the current directory and an example
project to explore.

Without `make`:

```bash
(cd frontend && npm ci && npm run build)
cargo build --release
```

## Configuration

Everything is optional and set through environment variables. Copy [`.env.example`](.env.example) to `.env`; the hub
reads `.env` from the current directory and then `~/.orqestrai/.env`.

| Variable | Default | Purpose |
|---|---|---|
| `HOST` / `PORT` | `127.0.0.1` / `3000` | Listen address |
| `ORQESTRAI_API_TOKEN` | none | Optional install token: admin access as the owner (scripts, emergency access) |
| `DATABASE_URL` | `sqlite://orqestrai.db?mode=rwc` | SQLite database |
| `ORQESTRAI_OWNER_ID` / `ORQESTRAI_OWNER_NAME` | `user-owner` / `Owner` | You, the Product Owner |
| `ORQESTRAI_MASTER_KEY` | generated in `~/.orqestrai/master.key` | Encrypts stored credentials |
| `ORQESTRAI_CLAUDE_BIN` / `ORQESTRAI_AGY_BIN` | found on `PATH` | Agent CLI locations |
| `GITHUB_TOKEN`, `GITHUB_WEBHOOK_SECRET` | none | GitHub integration |

### Users and access

On first start the UI asks you to create the **admin account** (or run
`orqestrai user create --username <you> --name "<Your name>" --role admin`). The admin invites the rest of the team from
the account menu → **Users** and gives each person a role: viewer, member, product owner or admin. Scripts, CI and MCP
clients over HTTP use personal API tokens (`Authorization: Bearer oqa_…`); MCP over stdio needs none.

### Access from other devices

With at least one user created:

```bash
./target/release/orqestrai serve --host 0.0.0.0
```

Read [SECURITY.md](SECURITY.md) before doing this: agents can run arbitrary code on the host.

## Connecting external agents (MCP)

Add OrqestrAI as an MCP server in your client. Example for a stdio client:

```json
{
  "mcpServers": {
    "orqestrai": {
      "command": "/path/to/orqestrai",
      "args": ["mcp", "--db", "/path/to/orqestrai.db", "--project", "proj-demo",
               "--role", "developer", "--agent-id", "agent-claude-dev", "--name", "Claude Developer"]
    }
  }
}
```

The **Conectar MCP** dialog (Agents view) generates this configuration with the right paths for your install.

For Claude Code, `orqestrai skill install` adds a skill to `~/.claude/skills/orqestrai` that teaches the agent the
OrqestrAI workflow for its role (states, gates, which tools to use and what it must never do). On connect, the MCP
server also tells the client its agent id, role, project and role rules.

## Documentation

- [User manual](docs/manual-de-usuario.md) (Spanish)
- [Architecture](docs/designs/architecture.md), [data model](docs/designs/data-model.md),
  [MCP specification](docs/designs/mcp-specification.md)
- [Deterministic containment](docs/designs/deterministic-containment.md) and
  [agentic engineering harness](docs/designs/agentic-engineering-harness-v2.md)
- [GitHub webhooks](docs/github_webhooks_guide.md)
- [Upgrading an existing installation](docs/guides/actualizar-instalacion.md) (Spanish)

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md). Security issues: [SECURITY.md](SECURITY.md).

## License

OrqestrAI is **fair source**, licensed under the [Functional Source License 1.1, Apache 2.0 Future License
(FSL-1.1-ALv2)](LICENSE.md).

- You may use, modify, fork and redistribute it, including inside your company, for any purpose **except** offering
  a commercial product or service that competes with OrqestrAI.
- Redistributions must keep the copyright notice and include or link to the license.
- Each release automatically becomes available under the **Apache License 2.0** two years after it is published.

This is not an OSI-approved open source license during those two years. See [fsl.software](https://fsl.software) for
details.
