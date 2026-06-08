# Data Contract

This document pins the AgenTrail bootstrap contract shared by Rust, the Web UI, and future ingestion work. It follows the `Follow-up Context Capsule` described in `docs/PRD.md`.

## Contract Ownership

- Rust owns the canonical domain model and must enforce persistence, state transitions, privacy-safe view models, path/URL validation, and ingestion validation.
- TypeScript mirrors the Rust shape for UI compilation and mock rendering.
- Future SQLite migrations and local API payloads must preserve these names unless a migration note updates this file.

## FollowUpContextCapsule

| Field | Type | Notes |
| --- | --- | --- |
| `id` | string | Local stable ID. |
| `source` | `codex-cli`, `chatgpt`, `cron`, `manual` | Origin adapter. |
| `sourceThreadId` | string or null | Stable source thread/session/automation ID when available. |
| `projectPath` | string or null | Sensitive; must be redacted by Rust view models in privacy mode. |
| `title` | string | Desktop-scannable title. |
| `summary` | string | Short context summary. |
| `lastAgentAction` | string | What the AI agent just did. |
| `waitingOn` | string | What needs user judgment or action. |
| `items` | `ChecklistItem[]` | Follow-up checklist. |
| `artifactPaths` | `ArtifactRef[]` | Registered local files or directories. |
| `urls` | `UrlRef[]` | External links. |
| `resumePrompt` | string | Suggested prompt for continuing in Codex/ChatGPT. |
| `sensitivityLevel` | `normal`, `private`, `secret` | Input sensitivity marker. |
| `ingestionStatus` | `received`, `deduped`, `invalid`, `failed` | Last ingestion result. |
| `dedupeKey` | string or null | External idempotency key. |
| `status` | `inbox`, `pinned`, `snoozed`, `done`, `archived` | Local display state. |
| `createdAt` | ISO-8601 string | Creation timestamp with offset. |
| `updatedAt` | ISO-8601 string | Last update timestamp with offset. |

## FollowUpViewModel

Rust returns `FollowUpViewModel` objects to the Web UI. The view model has the same desktop-facing fields as `FollowUpContextCapsule`, plus:

| Field | Type | Notes |
| --- | --- | --- |
| `privacyMode` | `off`, `hide_paths`, `blur_titles`, `private_summary` | Effective privacy mode after Rust applies both the requested UI mode and the capsule sensitivity level. |

The Web UI must not assume it receives raw capsule data. Rust currently enforces:

- `private` capsules are at least `hide_paths`, even when UI privacy is `off`.
- `secret` capsules are at least `blur_titles`.
- `hide_paths` removes structured project paths, source thread IDs, dedupe keys, and registered artifact paths; it also redacts obvious local path fragments from returned text fields.
- `private_summary` removes checklist text, artifact paths, URLs, project paths, source thread IDs, dedupe keys, and resume context from the returned view model.

## IngestionDropPayload

The Phase 1 minimal ingestion path accepts `.json` files in the local `ingest/inbox` directory. This payload is intentionally smaller than the future HTTP API and is converted by Rust into a full `FollowUpContextCapsule`.

| Field | Type | Notes |
| --- | --- | --- |
| `title` | string | Required. Empty titles are rejected. |
| `waitingOn` | string | Required. Empty waiting reasons are rejected. |
| `source` | optional `codex-cli`, `chatgpt`, `cron`, `manual` | Defaults to `codex-cli`. |
| `sourceThreadId` | optional string | Hidden by privacy-safe view models when needed. |
| `projectPath` | optional string | Hidden by privacy-safe view models when needed. |
| `summary` | optional string | Defaults to an imported follow-up summary. |
| `lastAgentAction` | optional string | Defaults to `Imported follow-up`. |
| `items` | optional string array | Defaults to one review checklist item. |
| `artifactPaths` | optional string array | NUL bytes are rejected. |
| `urls` | optional `{ url, label }[]` | Only `http://` and `https://` URLs are accepted. |
| `resumePrompt` | optional string | Defaults to a generic resume prompt. |
| `sensitivityLevel` | optional `normal`, `private`, `secret` | Defaults to `normal`. |
| `dedupeKey` | optional string | Existing keys are counted as deduped and do not create duplicate rows. |

## ShellStatus

Rust returns `ShellStatus` to keep the Web UI, tray/menu actions, and system shell behavior aligned.

| Field | Type | Notes |
| --- | --- | --- |
| `windowVisible` | boolean | Whether the companion card window is visible. |
| `globalShortcut` | string | Current show/hide shortcut label. |
| `trayEnabled` | boolean | Whether the tray/menu-bar entry is installed. |
| `windowStateEnabled` | boolean | Whether position persistence is enabled. |
| `privacyMode` | `off`, `hide_paths`, `blur_titles`, `private_summary` | Shared shell privacy mode used by UI requests for privacy-safe view models. |
| `ingestionPaused` | boolean | Shared shell ingestion pause state. When true, import commands refuse new drops. |

Rust emits `shell-status-changed` whenever tray/menu actions or UI commands change shell status. The Web UI listens to this event and updates its local controls.

## IngestionHealth

Rust returns `IngestionHealth` so the desktop card can explain file-drop source status before the full Phase 2 HTTP API exists.

| Field | Type | Notes |
| --- | --- | --- |
| `source` | `file_drop` | Current minimal ingestion adapter. |
| `status` | `ready`, `paused`, `error` | Derived from shell pause state and the latest ingestion error. |
| `paused` | boolean | Mirrors shared shell ingestion pause state. |
| `pendingDropCount` | number | Count of pending `.json` files in `ingest/inbox`. |
| `lastImportAt` | string or null | Process-local timestamp for the latest import attempt that completed. |
| `lastImportedCount` | number | Latest imported file count. |
| `lastDedupedCount` | number | Latest deduped file count. |
| `lastInvalidCount` | number | Latest invalid file count. |
| `lastError` | string or null | Latest source health error, such as an unreadable inbox. |
| `inboxDir` | string | File-drop inbox path. |
| `processedDir` | string | Imported and deduped file destination. |
| `invalidDir` | string | Invalid file destination. |
| `maxFileBytes` | number | Maximum accepted drop payload size. |

This is intentionally process-local for V0. It gives the UI a reliable Ready / Paused / Error surface without adding a separate source-health database table before the HTTP API exists.

## LocalApiStatus

Rust returns `LocalApiStatus` so the UI can show whether the local HTTP API is reachable and protected.

| Field | Type | Notes |
| --- | --- | --- |
| `serverRunning` | boolean | Whether the local HTTP listener started. |
| `bindAddress` | string | Always `127.0.0.1` in V0. |
| `port` | number | Random local port assigned at startup. |
| `tokenConfigured` | boolean | Whether `AGENTRAIL_API_TOKEN` was set when the app started. |
| `tokenEnvVar` | string | Name of the required token environment variable. |
| `maxBodyBytes` | number | Maximum accepted HTTP request body size. |
| `lastError` | string or null | Latest local API server error. |

The local HTTP API currently supports:

```http
POST /api/followups
GET /api/ingestion/status
```

Both endpoints require `Authorization: Bearer <token>` or `X-AgenTrail-Token: <token>`. If `AGENTRAIL_API_TOKEN` is missing, `/api/*` requests return `503` and do not write data. `POST /api/followups` accepts the same camelCase shape as `IngestionDropPayload`, applies the same Rust validation and dedupe rules as file-drop ingestion, and rejects bodies larger than `maxBodyBytes`.

## SQLite Storage

The canonical stored value remains `payload_json`, a serialized `FollowUpContextCapsule`. Rust also maintains indexed columns for query, migration, and ingestion behavior:

| Column | Source field | Notes |
| --- | --- | --- |
| `source` | `source` | Indexed for future source filters and health views. |
| `source_thread_id` | `sourceThreadId` | Nullable and privacy-sensitive. |
| `project_path` | `projectPath` | Nullable and privacy-sensitive. |
| `title` | `title` | Desktop-scannable title. |
| `waiting_on` | `waitingOn` | Context signal for card rows. |
| `sensitivity_level` | `sensitivityLevel` | Supports Rust-side privacy decisions. |
| `ingestion_status` | `ingestionStatus` | Indexed for future source health and failure views. |
| `dedupe_key` | `dedupeKey` | Indexed and used by file-drop ingestion to avoid duplicate cards. |
| `status` | `status` | Indexed and used by active follow-up queries. |
| `created_at` | `createdAt` | Creation timestamp. |
| `updated_at` | `updatedAt` | Indexed and used for active follow-up ordering. |

SQLite migrations are recorded in `schema_migrations`. Existing rows from the earlier JSON-only table are backfilled from `payload_json` during migration so dedupe and query indexes work after an app upgrade.

## Supporting Types

```ts
type SourceKind = "codex-cli" | "chatgpt" | "cron" | "manual";
type FollowUpState = "inbox" | "pinned" | "snoozed" | "done" | "archived";
type SensitivityLevel = "normal" | "private" | "secret";
type PrivacyMode = "off" | "hide_paths" | "blur_titles" | "private_summary";
type IngestionStatus = "received" | "deduped" | "invalid" | "failed";
type ArtifactKind = "file" | "directory";
```

## Bootstrap Evidence

- Rust source: `src-tauri/src/domain.rs`
- Tauri command: `list_followups`
- Storage source: `src-tauri/src/storage.rs`
- System shell source: `src-tauri/src/system_shell.rs`
- TypeScript mirror: `src/contracts/followup.ts`
- UI fallback seed: `src/contracts/seed.ts`

The seed data is intentionally small. On first run it is copied into the local SQLite database so the desktop demo starts with useful follow-ups but subsequent user actions persist locally.

## Current Commands

- `list_followups`
- `create_manual_followup`
- `get_ingestion_health`
- `get_local_api_status`
- `import_ingestion_drops`
- `open_followup_artifact`
- `open_followup_url`
- `set_shell_privacy_mode`
- `toggle_checklist_item`
- `set_followup_status`
- `toggle_ingestion_paused`

Each command returns privacy-safe `FollowUpViewModel` rows and accepts a `privacyMode` argument when it needs to refresh the list after a mutation. The current SQLite implementation stores the raw contract payload as JSON in a `followups` table and mirrors selected fields into indexed columns. This keeps the first desktop demo usable while leaving room for a later normalized schema migration.

`set_followup_status` validates state transitions in Rust before persisting them. Active follow-ups can move between active and closed states, but closed follow-ups cannot be reopened by the current V0 command surface.

`import_ingestion_drops` scans the app config `ingest/inbox` directory for `.json` files, imports valid payloads, moves imported and deduped files to `ingest/processed`, and moves invalid files to `ingest/invalid`.

`get_ingestion_health` reports file-drop source status, pending JSON count, inbox paths, latest import counts, and the latest source error. The Web UI uses this to show Ready, Paused, or Error before the full local HTTP API status panel is implemented.

`open_followup_artifact` accepts only a `followupId` and an `artifactId`. Rust loads the raw stored follow-up, verifies the artifact is registered on that follow-up, resolves relative paths under `projectPath`, rejects project-root escapes, confirms the file or directory exists, and then opens it through the Tauri opener plugin.

`open_followup_url` accepts only a `followupId` and a `urlId`. Rust loads the raw stored follow-up, verifies the URL is registered on that follow-up, and only opens `http://` or `https://` URLs.

`set_shell_privacy_mode` and `toggle_ingestion_paused` update process-local Rust shell state shared by tray/menu actions and the Web UI. `import_ingestion_drops` refuses to import while ingestion is paused.
