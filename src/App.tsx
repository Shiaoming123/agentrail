import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import "./App.css";
import type {
  FollowUpContextCapsule,
  FollowUpState,
  FollowUpViewModel,
  IngestionHealth,
  IngestionImportResult,
  ManualFollowUpInput,
  PrivacyMode,
} from "./contracts/followup";
import type { LocalApiStatus } from "./contracts/localApi";
import type { ShellStatus } from "./contracts/shell";
import { seedFollowUps } from "./contracts/seed";

const privacyModes: PrivacyMode[] = ["off", "hide_paths", "blur_titles", "private_summary"];

function sourceLabel(source: FollowUpContextCapsule["source"]) {
  const labels: Record<FollowUpContextCapsule["source"], string> = {
    "codex-cli": "Codex",
    chatgpt: "ChatGPT",
    cron: "Cron",
    manual: "Manual",
  };

  return labels[source];
}

function statusLabel(status: FollowUpState) {
  const labels: Record<FollowUpState, string> = {
    inbox: "Waiting",
    pinned: "Pinned",
    snoozed: "Snoozed",
    done: "Done",
    archived: "Archived",
  };

  return labels[status];
}

function compactPath(path: string | null) {
  if (!path) {
    return "";
  }

  const segments = path.split(/[\\/]/).filter(Boolean);
  return segments[segments.length - 1] ?? path;
}

function contextSignal(followUp: FollowUpViewModel) {
  const project = compactPath(followUp.projectPath);

  if (project) {
    return project;
  }

  if (followUp.sourceThreadId) {
    return followUp.sourceThreadId;
  }

  return `${sourceLabel(followUp.source)} source`;
}

function resourceSignal(followUp: FollowUpViewModel) {
  const signals = [];

  if (followUp.artifactPaths.length > 0) {
    signals.push(`${followUp.artifactPaths.length} artifact${followUp.artifactPaths.length === 1 ? "" : "s"}`);
  }

  if (followUp.urls.length > 0) {
    signals.push(`${followUp.urls.length} link${followUp.urls.length === 1 ? "" : "s"}`);
  }

  return signals.join(" · ");
}

function checklistSignal(followUp: FollowUpViewModel) {
  const remaining = followUp.items.filter((item) => !item.completed).length;

  if (remaining === 0 && followUp.items.length > 0) {
    return "Checklist clear";
  }

  return `${remaining} open item${remaining === 1 ? "" : "s"}`;
}

function ingestionHealthLabel(health: IngestionHealth | null) {
  if (!health) {
    return "Health unknown";
  }

  if (health.status === "paused") {
    return `Paused · ${health.pendingDropCount} pending`;
  }

  if (health.status === "error") {
    return health.lastError ? `Error · ${health.lastError}` : "Error";
  }

  return `Ready · ${health.pendingDropCount} pending`;
}

function lastImportLabel(health: IngestionHealth | null) {
  if (!health?.lastImportAt) {
    return "No imports yet";
  }

  return new Date(health.lastImportAt).toLocaleString();
}

function localApiLabel(status: LocalApiStatus | null) {
  if (!status) {
    return "API unknown";
  }

  if (status.lastError) {
    return `API error · ${status.lastError}`;
  }

  if (!status.serverRunning) {
    return "API stopped";
  }

  if (!status.tokenConfigured) {
    return `Token missing · ${status.tokenEnvVar}`;
  }

  return `API ready · ${status.bindAddress}:${status.port}`;
}

function localApiEndpoint(status: LocalApiStatus | null) {
  if (!status?.serverRunning || status.port === 0) {
    return "http://127.0.0.1:<port>";
  }

  return `http://${status.bindAddress}:${status.port}`;
}

function codexPromptTemplate(status: LocalApiStatus | null) {
  const endpoint = localApiEndpoint(status);
  const tokenEnvVar = status?.tokenEnvVar ?? "AGENTRAIL_API_TOKEN";

  return `When you finish this task, leave an AgenTrail follow-up by calling the user's local API.

Use this endpoint:
POST ${endpoint}/api/followups

Authentication:
- Read the token from $${tokenEnvVar}.
- Send it as Authorization: Bearer $${tokenEnvVar}.
- Never print, log, or store the token.

Payload rules:
- Use camelCase fields.
- Keep the body under 64KB.
- Include a stable dedupeKey for the project and task.
- Include source, sourceThreadId when available, projectPath when safe, title, waitingOn, items, artifactPaths, urls, resumePrompt, sensitivityLevel, and dedupeKey.

Example:
curl -X POST "${endpoint}/api/followups" \\
  -H "Authorization: Bearer $${tokenEnvVar}" \\
  -H "Content-Type: application/json" \\
  --data '{
    "source": "codex-cli",
    "title": "Review generated follow-up",
    "waitingOn": "Waiting on you · confirm the next action",
    "items": ["Review the completed work", "Decide the next action"],
    "dedupeKey": "replace-with-project-task-key"
  }'`;
}

function nextPrivacyMode(current: PrivacyMode) {
  const index = privacyModes.indexOf(current);
  return privacyModes[(index + 1) % privacyModes.length];
}

function privacyLabel(mode: PrivacyMode) {
  const labels: Record<PrivacyMode, string> = {
    off: "Off",
    hide_paths: "Hide paths",
    blur_titles: "Blur titles",
    private_summary: "Private",
  };

  return labels[mode];
}

function App() {
  const [followUps, setFollowUps] = useState<FollowUpViewModel[]>(seedFollowUps);
  const [loadState, setLoadState] = useState<"seed" | "tauri">("seed");
  const [ingestionStatus, setIngestionStatus] = useState("Drop JSON into inbox");
  const [ingestionHealth, setIngestionHealth] = useState<IngestionHealth | null>(null);
  const [localApiStatus, setLocalApiStatus] = useState<LocalApiStatus | null>(null);
  const [openStatus, setOpenStatus] = useState("");
  const [privacyMode, setPrivacyMode] = useState<PrivacyMode>("off");
  const [shellStatus, setShellStatus] = useState<ShellStatus | null>(null);
  const [selectedId, setSelectedId] = useState(seedFollowUps[0]?.id ?? "");
  const [draft, setDraft] = useState<ManualFollowUpInput>({
    title: "",
    waitingOn: "",
    summary: "",
  });

  useEffect(() => {
    let cancelled = false;

    async function loadFollowUps() {
      try {
        const data = await invoke<FollowUpViewModel[]>("list_followups", {
          privacyMode,
        });

        if (!cancelled) {
          setFollowUps(data);
          setLoadState("tauri");
          setSelectedId((current) => current || data[0]?.id || "");
        }
      } catch {
        if (!cancelled) {
          setLoadState("seed");
        }
      }
    }

    loadFollowUps();

    return () => {
      cancelled = true;
    };
  }, [privacyMode]);

  useEffect(() => {
    let cancelled = false;

    async function loadShellStatus() {
      try {
        const status = await invoke<ShellStatus>("get_shell_status");

        if (!cancelled) {
          setShellStatus(status);
          setPrivacyMode(status.privacyMode);
        }
      } catch {
        if (!cancelled) {
          setShellStatus(null);
        }
      }
    }

    loadShellStatus();

    return () => {
      cancelled = true;
    };
  }, []);

  useEffect(() => {
    refreshIngestionHealth();
    refreshLocalApiStatus();
  }, []);

  useEffect(() => {
    let unlisten: (() => void) | undefined;

    async function listenForShellStatus() {
      try {
        unlisten = await listen<ShellStatus>("shell-status-changed", (event) => {
          setShellStatus(event.payload);
          setPrivacyMode(event.payload.privacyMode);
          refreshIngestionHealth();
        });
      } catch {
        unlisten = undefined;
      }
    }

    listenForShellStatus();

    return () => {
      unlisten?.();
    };
  }, []);

  async function toggleWindow() {
    try {
      setShellStatus(await invoke<ShellStatus>("toggle_card_window"));
    } catch {
      setShellStatus(null);
    }
  }

  async function refreshIngestionHealth() {
    try {
      const health = await invoke<IngestionHealth>("get_ingestion_health");
      setIngestionHealth(health);
      setIngestionStatus(ingestionHealthLabel(health));
      return health;
    } catch {
      setIngestionStatus("Health unavailable");
      return null;
    }
  }

  async function refreshLocalApiStatus() {
    try {
      setLocalApiStatus(await invoke<LocalApiStatus>("get_local_api_status"));
    } catch {
      setLocalApiStatus(null);
    }
  }

  async function refreshWith(next: Promise<FollowUpViewModel[]>) {
    const data = await next;
    setFollowUps(data);
    setSelectedId((current) => {
      if (data.some((followUp) => followUp.id === current)) {
        return current;
      }

      return data[0]?.id || "";
    });
  }

  async function captureFollowUp(event: React.FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const title = draft.title.trim();
    const waitingOn = draft.waitingOn.trim();

    if (!title || !waitingOn) {
      return;
    }

    await refreshWith(
      invoke<FollowUpViewModel[]>("create_manual_followup", {
        input: {
          title,
          waitingOn,
          summary: draft.summary?.trim() || undefined,
        },
        privacyMode,
      }),
    );
    setDraft({ title: "", waitingOn: "", summary: "" });
  }

  async function toggleItem(followupId: string, itemId: string) {
    await refreshWith(
      invoke<FollowUpViewModel[]>("toggle_checklist_item", {
        followupId,
        itemId,
        privacyMode,
      }),
    );
  }

  async function setStatus(followupId: string, status: FollowUpState) {
    await refreshWith(
      invoke<FollowUpViewModel[]>("set_followup_status", {
        followupId,
        status,
        privacyMode,
      }),
    );
  }

  async function cyclePrivacyMode() {
    try {
      const nextMode = nextPrivacyMode(privacyMode);
      const status = await invoke<ShellStatus>("set_shell_privacy_mode", {
        privacyMode: nextMode,
      });
      setShellStatus(status);
      setPrivacyMode(status.privacyMode);
    } catch {
      setPrivacyMode((current) => nextPrivacyMode(current));
    }
  }

  async function toggleIngestionPaused() {
    try {
      const status = await invoke<ShellStatus>("toggle_ingestion_paused");
      setShellStatus(status);
      await refreshIngestionHealth();
    } catch {
      setIngestionStatus("Pause toggle failed");
    }
  }

  async function importDrops() {
    try {
      const status = await invoke<ShellStatus>("get_shell_status");
      setShellStatus(status);
      setPrivacyMode(status.privacyMode);
      if (status.ingestionPaused) {
        setIngestionStatus("Ingestion paused");
        return;
      }
    } catch {
      if (shellStatus?.ingestionPaused) {
        setIngestionStatus("Ingestion paused");
        return;
      }
    }

    try {
      const result = await invoke<IngestionImportResult>("import_ingestion_drops", {
        privacyMode,
      });
      setFollowUps(result.followups);
      setSelectedId((current) => {
        if (result.followups.some((followUp) => followUp.id === current)) {
          return current;
        }

        return result.followups[0]?.id || "";
      });
      setLoadState("tauri");
      setIngestionStatus(
        `${result.importedCount} imported · ${result.dedupedCount} deduped · ${result.invalidCount} invalid`,
      );
      await refreshIngestionHealth();
    } catch {
      await refreshIngestionHealth();
      setIngestionStatus("Import failed");
    }
  }

  async function openArtifact(followupId: string, artifactId: string) {
    try {
      await invoke("open_followup_artifact", {
        followupId,
        artifactId,
      });
      setOpenStatus("Opened artifact");
    } catch {
      setOpenStatus("Artifact could not be opened");
    }
  }

  async function openUrl(followupId: string, urlId: string) {
    try {
      await invoke("open_followup_url", {
        followupId,
        urlId,
      });
      setOpenStatus("Opened URL");
    } catch {
      setOpenStatus("URL could not be opened");
    }
  }

  async function copyResumePrompt(prompt: string) {
    try {
      await navigator.clipboard.writeText(prompt);
      setOpenStatus("Resume prompt copied");
    } catch {
      setOpenStatus("Resume prompt could not be copied");
    }
  }

  async function copyCodexPrompt() {
    try {
      await navigator.clipboard.writeText(codexPromptTemplate(localApiStatus));
      setOpenStatus("Codex prompt copied");
    } catch {
      setOpenStatus("Codex prompt could not be copied");
    }
  }

  const selected = followUps.find((followUp) => followUp.id === selectedId) ?? followUps[0];
  const openCount = followUps.filter((followUp) => followUp.status !== "done" && followUp.status !== "archived").length;
  const activeSources = Array.from(new Set(followUps.map((followUp) => sourceLabel(followUp.source)))).join(" · ");

  return (
    <main className="app-shell">
      <section className="desktop-card" aria-label="AgenTrail desktop card">
        <header className="card-header" data-tauri-drag-region>
          <div className="brand">
            <span className="app-mark">AT</span>
            <div>
              <h1>AgenTrail</h1>
              <p>{openCount} follow-ups from agents</p>
            </div>
          </div>
          <div className="header-status">
            <span className={shellStatus?.ingestionPaused ? "health-dot paused" : "health-dot ready"} />
            <span className="count-badge">{openCount}</span>
          </div>
        </header>

        <div className="source-strip" aria-label="Source status">
          <span>{activeSources || "No active sources"}</span>
          <strong>{ingestionHealthLabel(ingestionHealth)}</strong>
        </div>

        <div className="follow-list">
          {followUps.slice(0, 5).map((followUp) => (
            <button
              className={followUp.id === selected?.id ? "follow-row selected" : "follow-row"}
              key={followUp.id}
              onClick={() => setSelectedId(followUp.id)}
              type="button"
            >
              <span className={`status-dot ${followUp.status}`} aria-hidden="true" />
              <div className="row-main">
                <div className="row-title-line">
                  <h2>{followUp.title}</h2>
                  <span className="source-tag">{sourceLabel(followUp.source)}</span>
                </div>
                <p className="waiting-reason">{followUp.waitingOn}</p>
                <div className="context-line">
                  <span>{statusLabel(followUp.status)}</span>
                  <span>{contextSignal(followUp)}</span>
                  <span>{checklistSignal(followUp)}</span>
                  {resourceSignal(followUp) ? <span>{resourceSignal(followUp)}</span> : null}
                </div>
              </div>
            </button>
          ))}
        </div>

        <form className="capture-form" onSubmit={captureFollowUp}>
          <input
            aria-label="Follow-up title"
            onChange={(event) => setDraft((current) => ({ ...current, title: event.target.value }))}
            placeholder="New follow-up"
            value={draft.title}
          />
          <input
            aria-label="Waiting on"
            onChange={(event) => setDraft((current) => ({ ...current, waitingOn: event.target.value }))}
            placeholder="Waiting on..."
            value={draft.waitingOn}
          />
          <button type="submit">Add</button>
        </form>

        <footer className="card-footer">
          <p>
            {shellStatus ? `Shortcut ${shellStatus.globalShortcut}` : `Contract ${loadState}`} · Privacy{" "}
            {privacyLabel(privacyMode)}
          </p>
          <div className="footer-actions">
            <button type="button" onClick={importDrops} aria-label="Import ingestion drop files">
              Import
            </button>
            <button type="button" onClick={toggleIngestionPaused} aria-label="Pause or resume ingestion">
              {shellStatus?.ingestionPaused ? "Resume" : "Pause"}
            </button>
            <button type="button" onClick={toggleWindow} aria-label="Show or hide card window">
              Hide
            </button>
            <button type="button" onClick={cyclePrivacyMode} aria-label="Cycle privacy mode">
              {privacyLabel(privacyMode)}
            </button>
          </div>
        </footer>
      </section>

      {selected ? (
        <section className="detail-panel" aria-label="Selected follow-up detail">
          <div className="detail-tags">
            <span>{sourceLabel(selected.source)}</span>
            <span>{selected.ingestionStatus}</span>
            <span>{selected.sensitivityLevel}</span>
            <span>{privacyLabel(selected.privacyMode)}</span>
            <span>{ingestionStatus}</span>
          </div>
          <h2>{selected.title}</h2>
          <p>{selected.summary}</p>

          <div className="source-health" aria-label="Ingestion source health">
            <div className="connection-summary">
              <span>Connection</span>
              <strong>{localApiLabel(localApiStatus)}</strong>
            </div>
            <div>
              <span>File drop</span>
              <strong>{ingestionHealthLabel(ingestionHealth)}</strong>
            </div>
            <div>
              <span>Last import</span>
              <strong>{lastImportLabel(ingestionHealth)}</strong>
            </div>
            <div>
              <span>Last result</span>
              <strong>
                {ingestionHealth
                  ? `${ingestionHealth.lastImportedCount} imported · ${ingestionHealth.lastDedupedCount} deduped · ${ingestionHealth.lastInvalidCount} invalid`
                  : "Unknown"}
              </strong>
            </div>
            <div>
              <span>Inbox</span>
              <strong>{ingestionHealth?.inboxDir ?? "Unavailable"}</strong>
            </div>
            <div>
              <span>Local API</span>
              <strong>{localApiLabel(localApiStatus)}</strong>
            </div>
            <div>
              <span>API limit</span>
              <strong>{localApiStatus ? `${localApiStatus.maxBodyBytes} bytes` : "Unavailable"}</strong>
            </div>
          </div>

          <div className="connection-actions" aria-label="Connection actions">
            <button type="button" onClick={copyCodexPrompt}>
              Copy Codex prompt
            </button>
            <button
              type="button"
              onClick={() => {
                refreshIngestionHealth();
                refreshLocalApiStatus();
              }}
            >
              Refresh connection
            </button>
          </div>

          <div className="context-rail" aria-label="Follow-up context">
            <div>
              <span>Waiting</span>
              <strong>{selected.waitingOn}</strong>
            </div>
            <div>
              <span>Last action</span>
              <strong>{selected.lastAgentAction}</strong>
            </div>
            <div>
              <span>Project or thread</span>
              <strong>{contextSignal(selected)}</strong>
            </div>
            <div>
              <span>Updated</span>
              <strong>{new Date(selected.updatedAt).toLocaleString()}</strong>
            </div>
          </div>

          <div className="checklist">
            <div className="section-heading">
              <h3>Checklist</h3>
              <span>{checklistSignal(selected)}</span>
            </div>
            {selected.items.map((item) => (
              <button className="check-item" key={item.id} onClick={() => toggleItem(selected.id, item.id)} type="button">
                <span className={item.completed ? "check done" : "check"}>{item.completed ? "✓" : ""}</span>
                <span>{item.text}</span>
              </button>
            ))}
          </div>

          <div className="resume-box">
            <div className="section-heading">
              <h3>Resume context</h3>
              <button type="button" onClick={() => copyResumePrompt(selected.resumePrompt)}>
                Copy
              </button>
            </div>
            <p>{selected.resumePrompt}</p>
          </div>

          {selected.artifactPaths.length > 0 || selected.urls.length > 0 ? (
            <div className="resource-panel">
              {selected.artifactPaths.length > 0 ? (
                <div className="resource-list">
                  <h3>Artifacts</h3>
                  {selected.artifactPaths.map((artifact) => (
                    <button
                      className="resource-button"
                      key={artifact.id}
                      onClick={() => openArtifact(selected.id, artifact.id)}
                      type="button"
                    >
                      <span>{artifact.path}</span>
                      <strong>Open</strong>
                    </button>
                  ))}
                </div>
              ) : null}

              {selected.urls.length > 0 ? (
                <div className="resource-list">
                  <h3>Links</h3>
                  {selected.urls.map((url) => (
                    <button className="resource-button" key={url.id} onClick={() => openUrl(selected.id, url.id)} type="button">
                      <span>{url.label ?? url.url}</span>
                      <strong>Open</strong>
                    </button>
                  ))}
                </div>
              ) : null}
              {openStatus ? <p className="open-status">{openStatus}</p> : null}
            </div>
          ) : null}

          <div className="detail-actions">
            <button type="button" onClick={() => setStatus(selected.id, "snoozed")}>
              Snooze
            </button>
            <button type="button" onClick={() => setStatus(selected.id, "done")}>
              Done
            </button>
            <button type="button" onClick={() => setStatus(selected.id, "archived")}>
              Archive
            </button>
          </div>
        </section>
      ) : null}
    </main>
  );
}

export default App;
