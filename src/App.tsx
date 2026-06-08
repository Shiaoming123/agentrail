import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import "./App.css";
import type {
  FollowUpContextCapsule,
  FollowUpState,
  FollowUpViewModel,
  IngestionImportResult,
  ManualFollowUpInput,
  PrivacyMode,
} from "./contracts/followup";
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
    let unlisten: (() => void) | undefined;

    async function listenForShellStatus() {
      try {
        unlisten = await listen<ShellStatus>("shell-status-changed", (event) => {
          setShellStatus(event.payload);
          setPrivacyMode(event.payload.privacyMode);
          setIngestionStatus(event.payload.ingestionPaused ? "Ingestion paused" : "Ingestion ready");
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
      setIngestionStatus(status.ingestionPaused ? "Ingestion paused" : "Ingestion ready");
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
    } catch {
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

  const selected = followUps.find((followUp) => followUp.id === selectedId) ?? followUps[0];
  const openCount = followUps.filter((followUp) => followUp.status !== "done" && followUp.status !== "archived").length;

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
          <span className="count-badge">{openCount}</span>
        </header>

        <div className="follow-list">
          {followUps.slice(0, 5).map((followUp) => (
            <article
              className={followUp.id === selected?.id ? "follow-row selected" : "follow-row"}
              key={followUp.id}
              onClick={() => setSelectedId(followUp.id)}
            >
              <span className={`status-dot ${followUp.status}`} aria-hidden="true" />
              <div className="row-copy">
                <h2>{followUp.title}</h2>
                <p>{followUp.waitingOn}</p>
              </div>
              <span className="source-tag">{sourceLabel(followUp.source)}</span>
            </article>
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
          <span>
            {shellStatus ? `Shortcut ${shellStatus.globalShortcut}` : `Contract ${loadState}`} · Privacy{" "}
            {privacyLabel(privacyMode)}
          </span>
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

          <div className="checklist">
            {selected.items.map((item) => (
              <button className="check-item" key={item.id} onClick={() => toggleItem(selected.id, item.id)} type="button">
                <span className={item.completed ? "check done" : "check"}>{item.completed ? "✓" : ""}</span>
                <span>{item.text}</span>
              </button>
            ))}
          </div>

          <div className="resume-box">
            <h3>Resume context</h3>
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
