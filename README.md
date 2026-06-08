# AgenTrail

AgenTrail is a local-first desktop companion for AI agent follow-ups. It turns outputs from Codex, ChatGPT, cron jobs, and automation workflows into small desktop cards that can be scanned, resumed, snoozed, archived, or handed back to an AI agent.

The project is currently moving from product and visual prototype into the Tauri MVP bootstrap.

## Current Artifacts

- Product requirements: [docs/PRD.md](docs/PRD.md)
- Roadmap: [docs/ROADMAP.md](docs/ROADMAP.md)
- Shared agent workflow: [AGENTS.md](AGENTS.md)
- Bootstrap data contract: [docs/DATA_CONTRACT.md](docs/DATA_CONTRACT.md)
- Codex local API prompt template: [docs/CODEX_PROMPT_TEMPLATE.md](docs/CODEX_PROMPT_TEMPLATE.md)
- macOS development policy: [docs/MACOS_DEVELOPMENT.md](docs/MACOS_DEVELOPMENT.md)
- Static prototype: [design/prototype.html](design/prototype.html)
- Prototype screenshots: [design/screens](design/screens)

## Product Direction

The core direction is a desktop companion layer rather than a full todo app:

- A calm desktop card for glanceable AI follow-ups.
- Tray/menu-bar and global shortcut entry points.
- Local-first ingestion from Codex, scripts, cron, and future adapters.
- A Rust local engine behind Tauri for SQLite, privacy-safe view models, state transitions, and system integration.

## MVP Assumptions

- Tauri v2 remains the preferred desktop shell.
- Rust owns trusted local logic; the Web UI owns visual and interaction iteration.
- macOS and Windows are the primary desktop targets.
- Cloud sync, team collaboration, billing, and native WidgetKit/Windows Widgets are not part of the MVP.

## Prototype

Open the static prototype directly in a browser:

```bash
open design/prototype.html
```

Or serve the project locally:

```bash
python3 -m http.server 4173
```

Then open <http://127.0.0.1:4173/design/prototype.html>.

## App Bootstrap

Install dependencies:

```bash
npm install
```

Run the frontend preview only. This is a developer convenience for UI iteration, not the product surface:

```bash
npm run dev
```

Run the Tauri desktop shell:

```bash
npm run tauri:dev
```

Verify the bootstrap:

```bash
npm run typecheck
npm run build
cd src-tauri && cargo test
```

The first app skeleton exposes a Rust Tauri command named `list_followups` and mirrors the same `FollowUpContextCapsule` shape in TypeScript. The seed data is intentionally small so future branches can build ingestion, privacy view models, and the UI independently without changing the contract casually.

The product target is the Tauri desktop app. Do not treat a localhost-only preview as completing desktop requirements such as window behavior, tray/menu-bar behavior, global shortcuts, file opening, or privacy-safe native integration.

Current desktop shell bootstrap includes:

- fixed 380x520 borderless companion-card window.
- always-on-top and skip-taskbar window hints.
- close-button hides the card instead of quitting.
- tray/menu-bar entries for show, hide, toggle, and quit.
- global shortcut `CommandOrControl+Shift+J` for show/hide.
- window position persistence through the Tauri window-state plugin.
- shared Rust shell state for card privacy mode and ingestion pause/resume.
- SQLite-backed local follow-up storage with schema migration records and indexed follow-up columns.
- manual capture from the desktop card.
- checklist toggling, done, and archive actions persisted locally.
- Rust-side follow-up status transition checks.
- Rust-side privacy-safe follow-up view models with a card-level privacy mode toggle.
- Rust-side local path redaction inside privacy-safe text view models.
- context-rich desktop rows with source, waiting reason, project/thread, checklist, and artifact/link signals.
- expanded detail context rail with checklist, resume prompt copy, artifact/URL opening, snooze, done, and archive actions.
- minimal file-drop ingestion from the app config `ingest/inbox` directory.
- file-drop source health for Ready, Paused, Error, pending JSON count, last import counts, and inbox paths.
- local HTTP API bound to `127.0.0.1` with required `AGENTRAIL_API_TOKEN`, random startup port, payload size limits, and shared Rust ingestion validation.
- Rust-validated opening for registered artifact files/directories and registered HTTP(S) URLs.

## Minimal Ingestion

The current ingestion path is a local file drop. It is intentionally smaller than the full HTTP API planned for Phase 2, but it already lets Codex, cron, or shell scripts write a follow-up into AgenTrail.

On macOS, create the inbox and copy a JSON payload:

```bash
mkdir -p "$HOME/Library/Application Support/app.agentrail.desktop/ingest/inbox"
cp examples/ingestion-drop.codex.json \
  "$HOME/Library/Application Support/app.agentrail.desktop/ingest/inbox/example-codex-drop.json"
```

Then run the desktop app and press `Import` on the card. AgenTrail imports `.json` files up to 64KB, rejects malformed payloads, moves imported files to `ingest/processed`, moves invalid files to `ingest/invalid`, and uses `dedupeKey` to avoid duplicate cards.

## Local HTTP API

The local API is a Phase 2 entry path for Codex, cron, and shell scripts. It binds only to `127.0.0.1`, uses a random startup port, and requires a token configured before the desktop app starts:

```bash
export AGENTRAIL_API_TOKEN="replace-with-a-local-token"
npm run tauri:dev
```

The current endpoints are:

- `POST /api/followups`
- `GET /api/ingestion/status`

The UI shows the active bind address, port, token status, and max body size. Example write request:

```bash
curl -X POST "http://127.0.0.1:<port>/api/followups" \
  -H "Authorization: Bearer $AGENTRAIL_API_TOKEN" \
  -H "Content-Type: application/json" \
  --data '{
    "source": "cron",
    "title": "Review nightly learning note",
    "waitingOn": "Learning added · pick one next action",
    "items": ["Open the note", "Decide whether to continue"],
    "dedupeKey": "nightly-learning-note"
  }'
```

If `AGENTRAIL_API_TOKEN` is missing, `/api/*` returns `503` and does not write data. Payloads share the same validation, URL scheme whitelist, 64KB size limit, and dedupe behavior as file-drop ingestion.

The detail panel includes a connection area with Local API, file-drop health, inbox path, max body size, and a `Copy Codex prompt` action. The static prompt template lives in [docs/CODEX_PROMPT_TEMPLATE.md](docs/CODEX_PROMPT_TEMPLATE.md); the in-app copy action fills in the active local API port.

To smoke-check a running local API, use the active port shown in the app:

```bash
AGENTRAIL_API_TOKEN="replace-with-a-local-token" npm run verify:local-api -- <port>
```

The smoke check verifies status, unauthorized rejection, authorized write, and dedupe behavior. It writes one follow-up with `dedupeKey` set to `agentrail-local-api-smoke`; repeated runs should dedupe that same smoke card rather than creating more cards.
