# Changelog

All notable changes to OrqestrAI are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project uses [Semantic Versioning](https://semver.org/).

Each release is licensed under FSL-1.1-ALv2 and becomes available under Apache-2.0 two years after its release date.

## [Unreleased]

## [0.2.0] - 2026-12-05

### Added

- Resumable agent turns: each Claude Code turn runs with its own session id. If OrqestrAI stops in the middle of a
  turn, the next turn of the same task resumes that session (`claude --resume`) instead of starting over (up to
  2 times per task, within 48 hours; falls back to a fresh turn when the session no longer exists).
- "Esperando por ti" inbox: one view, with a counter in the sidebar, of everything waiting for the Product Owner
  (stories to accept, blocked stories, approval and plan gates, refinement drafts, proposed invariants and decisions,
  and a tripped circuit breaker). Also available as `GET /api/projects/{id}/inbox`.
- Claude Code skill (`orqestrai skill install` / `orqestrai skill print`) describing the OrqestrAI workflow per role.
- The MCP server now returns instructions on connect: the agent's id, role, project and role rules.
- `orqestrai --version` prints the installed version.

## [0.1.0] - 2026-12-04

First public release.

### Added

- Single-binary hub (Axum + SQLite WAL) with an embedded Svelte 5 UI and several light and dark themes.
- Scrum workspace: projects, backlog, epics, sprints with capacity and velocity, story dependencies and approval gates.
- Agent team: role catalog with rules and allowed tools, versioned agent definitions (Agent Studio), conversational
  Agent Factory and capability matching.
- Refinement Studio where agents discuss and draft stories with acceptance criteria.
- Autonomous runner: per-story git worktrees, leases, circuit breaker, blind QA audit and Scrum Master integration
  gate. Story-to-repository routing configurable per repository (keywords, default repository, test instructions).
  Per-repository build settings: extra git-ignored files copied into each story worktree (e.g. Xcode's
  `Package.resolved`), test instructions shared by developer and QA with a `{story_branch}` placeholder, and a turn
  time budget for slow builds.
- Deterministic verification gate: a per-repository command runs in the story worktree before the QA audit. A
  non-zero exit sends the story back to the developer with the output tail; a command that cannot run or times out
  blocks the story (fail-closed).
- Sprint Review with per-sprint deliverables stored in the database and Product Owner observations.
- Rework traceability: stories sent back by the PO show whether they are still in correction or already attended
  by an agent and ready to re-test (board, story detail, Sprint Review and the journey bar).
- Project invariants with role-based governance: the Architect agent proposes, the PO activates; active invariants
  are injected into developer prompts and the QA audit, which rejects critical/error violations. MCP tools
  `invariants_list`, `invariants_propose` and `evidence_get` scoped by role.
- Sprint Planning by the Tech Lead agent: it reads the story, criteria, invariants and the repository code (read-only
  temporary worktree) and creates the developer tasks, recording non-developer items (architect approvals, PO
  validations) separately. Requests from the UI or the Architect (`planning_request`) go through a queue processed by
  the hub; only unblocked stories are planned, always on the sprint branch. Optional plan review gate
  (`revisar-plan` / `plan-aprobado`).
- Story dependency management in Sprint Planning, REST (`DELETE` added) and MCP (`dependencies_*` for Architect and
  Tech Lead), with cycle, duplicate and cross-project validation.
- Single shared real-time connection (SSE) with automatic reconnect; live Refinement Studio including messages
  written directly by stdio MCP agents.
- Engineering analytics computed from recorded data: burndown, cumulative flow, control chart, lead and cycle time,
  quality funnel, first pass yield, rework, autonomy and per-agent activity.
- FinOps: token and cost tracking per story, agent and sprint.
- MCP server over stdio and HTTP (JSON-RPC 2.0).
- Multi-user accounts: first-run admin setup, Argon2id passwords with a policy (8+ characters, uppercase, digit, special character; weaker
  existing passwords must be changed at next login), HttpOnly SameSite=Strict sessions with idle and
  absolute expiry, login lockout, role permissions (viewer, member, product owner, admin), user management from the
  UI and `orqestrai user` CLI, named revocable API tokens, and actions attributed to the signed-in person.
  Self-service password recovery with one-time recovery codes. The UI hides actions the role does not allow.
  Notifications go to each product owner and admin, and `@username` mentions reach that person.
- Security defaults: listens on `127.0.0.1`; listening elsewhere requires users or an install token; cross-origin
  mutations rejected for browser sessions; closed CORS; AES-256-GCM encryption of stored credentials with a generated
  master key.
- Configuration through environment variables, `.env` and `~/.orqestrai/.env`.
- Upgrade guide for existing installations (`docs/guides/actualizar-instalacion.md`) and a migration checksum
  script (`scripts/fix_migration_checksums.sh`).

[0.2.0]: https://github.com/JesusCabreraReveles/orqestrai/releases/tag/v0.2.0
[0.1.0]: https://github.com/JesusCabreraReveles/orqestrai/releases/tag/v0.1.0
