# Codex Follow-up Prompt Template

Use this prompt at the end of a Codex task when AgenTrail is running locally with `AGENTRAIL_API_TOKEN` configured.

```text
When you finish this task, leave an AgenTrail follow-up by calling the user's local API.

Use this endpoint:
POST http://127.0.0.1:<port>/api/followups

Authentication:
- Read the token from $AGENTRAIL_API_TOKEN.
- Send it as Authorization: Bearer $AGENTRAIL_API_TOKEN.
- Never print, log, or store the token.

Payload rules:
- Use camelCase fields.
- Keep the body under 64KB.
- Include a stable dedupeKey for the project and task.
- Include source, sourceThreadId when available, projectPath when safe, title, waitingOn, items, artifactPaths, urls, resumePrompt, sensitivityLevel, and dedupeKey.

Example:
curl -X POST "http://127.0.0.1:<port>/api/followups" \
  -H "Authorization: Bearer $AGENTRAIL_API_TOKEN" \
  -H "Content-Type: application/json" \
  --data '{
    "source": "codex-cli",
    "title": "Review generated follow-up",
    "waitingOn": "Waiting on you · confirm the next action",
    "items": ["Review the completed work", "Decide the next action"],
    "dedupeKey": "replace-with-project-task-key"
  }'
```

Replace `<port>` with the Local API port shown in the AgenTrail connection panel.
