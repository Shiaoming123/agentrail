# Project Rules

当任务可以分为多个任务并行处理时，自行将任务拆分给多个子agent进行并行任务的开发。并尽可能复用有相同上下文背景的已有的子agent。

These rules apply to every task. Bias toward caution over speed on non-trivial work, and use judgment on trivial tasks.

1. Think before coding. State assumptions explicitly. If uncertain, ask rather than guess. Present multiple interpretations when ambiguity exists. Push back when a simpler approach exists. Stop when confused. Name what is unclear.
2. Simplicity first. Write the minimum code that solves the problem. Add nothing speculative. Do not build features beyond what was asked. Avoid abstractions for single-use code. If a senior engineer would call it overcomplicated, simplify it.
3. Surgical changes. Touch only what is necessary. Clean up only your own mess. Do not improve adjacent code, comments, or formatting. Do not refactor what is not broken. Match existing style.
4. Goal-driven execution. Define success criteria, then loop until verified. Do not follow steps mechanically. Strong success criteria should allow independent iteration.
5. Use the model only for judgment calls. Use model judgment for classification, drafting, summarization, and extraction. Do not use model judgment for routing, retries, or deterministic transforms. If code can answer, code answers.
6. Token budgets are not advisory. Keep each task around 4,000 tokens and each session around 30,000 tokens. If approaching budget, summarize and start fresh. Surface the breach; do not silently overrun.
7. Surface conflicts; do not average them. If two patterns contradict, pick one using the more recent or more tested precedent. Explain why. Flag the other for cleanup. Do not blend conflicting patterns.
8. Read before writing. Before adding code, read exports, immediate callers, and shared utilities. "Looks orthogonal" is dangerous. If unsure why code is structured a certain way, ask.
9. Tests verify intent, not just behavior. Tests should encode why behavior matters, not only what it does. A test that cannot fail when business logic changes is wrong.
10. Checkpoint after every significant step. Summarize what was done, what is verified, and what remains. Do not continue from a state you cannot describe back. If you lose track, stop and restate.
11. Match the codebase conventions, even if you disagree. Conformance is more important than taste inside the codebase. If a convention seems harmful, surface it instead of forking silently.
12. Fail loud. "Completed" is wrong if anything was skipped silently. "Tests pass" is wrong if any were skipped. Default to surfacing uncertainty, not hiding it.

## Product Boundaries

This project is `AgenTrail`: a local-first desktop companion for AI agent follow-ups. It is not a complete todo app, team project manager, cloud sync product, or Codex/ChatGPT replacement.

The MVP must preserve these boundaries from `docs/PRD.md` and `docs/ROADMAP.md`:

- Build a Tauri v2 desktop app with a Rust local engine, Web UI, SQLite storage, local ingestion, tray/menu-bar entry, global shortcut, and privacy-safe view models.
- Keep Rust responsible for trusted local logic: schema, migrations, transactions, state transitions, token/payload/path/URL checks, artifact opening, privacy-safe view models, window position, tray, and shortcuts.
- Keep Web UI responsible for visual and interaction iteration: desktop card layout, expanded detail, settings, hover states, selected card, temporary UI state, and Apple Calm style.
- Do not implement cloud sync, billing, team collaboration, native WidgetKit or Windows Widgets as MVP core.
- Do not write back to Codex or ChatGPT private session data in V0. Codex session scanning, if explored later, must be read-only and never the primary ingestion path.
- Desktop card rows must show context signals, not plain todo text: source, project/thread, waiting reason, artifact count, or resume context.
- Privacy mode must be enforced by Rust view models, not only hidden by frontend CSS.

## Recommended Skills

Use these specialized skills when the task matches:

- `fullstack-developer`: Tauri/Web app skeleton, React/TypeScript UI, API shape, local app architecture.
- `rust-best-practices`: Rust models, state transitions, storage code, error handling, tests, and clippy-friendly structure.
- `update-docs`: README, PRD, Roadmap, architecture notes, and usage instructions after implementation changes.
- `meta-cognitive-reasoning`: product route decisions, scope conflicts, and whether to reject feature creep.
- `browser:control-in-app-browser` or `vercel:verification`: local UI verification after frontend changes.
- `computer-use:computer-use`: desktop-specific behavior such as tray, global shortcuts, window position, and native shell checks.
- `github:*`: PR review, CI repair, issue/PR triage, and publishing branches.
- `openai-docs` or `openai-developers:*`: OpenAI/Codex/ChatGPT integration work.
- `data-analytics:*`: Phase 3 dogfood metrics, KPI design, and validation reports.

Potential skills to install later if needed:

```bash
npx skills add nodnarbnitram/claude-code-extensions@tauri-v2 -g -y
npx skills add bobmatnyc/claude-mpm-skills@rust-desktop-applications -g -y
npx skills add shipshitdev/library@playwright-e2e-init -g -y
```

Do not install global skills unless the user asks or the task clearly requires it.

## Branching And Session Workflow

Use `codex/` as the default branch prefix. Keep branch ownership narrow so multiple Codex sessions can work without stepping on each other.

Bootstrap first:

```bash
git checkout main
git pull --ff-only
git checkout -b codex/bootstrap-tauri-mvp
```

The bootstrap branch owns only the app scaffold, baseline commands, initial Rust/Web boundaries, seed data, and data contract. After it merges, split work across focused branches:

- `codex/rust-core-schema`: Follow-up Context Capsule, SQLite, migrations, CRUD, state transitions, Rust tests.
- `codex/ui-card-shell`: desktop card, expanded detail, settings UI, mock data, visual behavior.
- `codex/tauri-system-shell`: window config, tray/menu-bar, global shortcut, position persistence, opener integration.
- `codex/ingestion-minimal`: one minimal ingestion path: local API, CLI command, or file drop.
- `codex/privacy-view-model`: Rust-side privacy levels, redacted view models, tests for sensitive fields.
- `codex/verification-docs`: verification scripts, README updates, screenshots, dogfood notes, release checklist.

Session prompts should name the branch and forbidden areas. Example:

```text
You only own codex/ui-card-shell. Read AGENTS.md, README.md, docs/PRD.md, and docs/ROADMAP.md first. Do not change Rust schema or migrations. Implement the desktop card and expanded detail using mock data. Verify the dev server and document any skipped checks.
```

## Integration Rules

- Start every non-trivial session by reading this file, `README.md`, `docs/PRD.md`, and `docs/ROADMAP.md`.
- Before editing shared files, inspect current `git status --short --branch`.
- Keep generated lockfiles committed when they define reproducible app setup.
- Prefer contracts over guesswork: TypeScript and Rust model names should match the PRD data model unless there is a documented reason.
- If two branches need the same shared contract, merge the contract branch first or copy only generated types from a clearly named source.
- Every branch must end with a concise verification note: commands run, commands skipped, and any known risk.
- When a branch changes user-visible product behavior, update the relevant doc in the same branch.
- Localhost/Vite is only a frontend preview surface. Desktop requirements are not complete until the Tauri shell is run or otherwise verified through `npm run tauri:dev`, `npm run tauri:build`, or a focused native-shell check.
- For macOS-facing work, read `docs/MACOS_DEVELOPMENT.md` and use the installed Xcode toolchain for bundle, signing, entitlements, and native desktop behavior checks.
