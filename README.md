# Codex Companion Card

Codex Companion Card is a local-first desktop companion concept for AI agent follow-ups. It turns outputs from Codex, ChatGPT, cron jobs, and automation workflows into small desktop cards that can be scanned, resumed, snoozed, archived, or handed back to an AI agent.

The project is currently in the product and visual prototype stage.

## Current Artifacts

- Product requirements: [docs/PRD.md](docs/PRD.md)
- Roadmap: [docs/ROADMAP.md](docs/ROADMAP.md)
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

