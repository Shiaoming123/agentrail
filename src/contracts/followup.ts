export type SourceKind = "codex-cli" | "chatgpt" | "cron" | "manual";

export type FollowUpState = "inbox" | "pinned" | "snoozed" | "done" | "archived";

export type SensitivityLevel = "normal" | "private" | "secret";

export type PrivacyMode = "off" | "hide_paths" | "blur_titles" | "private_summary";

export type IngestionStatus = "received" | "deduped" | "invalid" | "failed";

export type ArtifactKind = "file" | "directory";

export interface ChecklistItem {
  id: string;
  text: string;
  completed: boolean;
}

export interface ArtifactRef {
  id: string;
  path: string;
  kind: ArtifactKind;
}

export interface UrlRef {
  id: string;
  url: string;
  label: string | null;
}

export interface FollowUpContextCapsule {
  id: string;
  source: SourceKind;
  sourceThreadId: string | null;
  projectPath: string | null;
  title: string;
  summary: string;
  lastAgentAction: string;
  waitingOn: string;
  items: ChecklistItem[];
  artifactPaths: ArtifactRef[];
  urls: UrlRef[];
  resumePrompt: string;
  sensitivityLevel: SensitivityLevel;
  ingestionStatus: IngestionStatus;
  dedupeKey: string | null;
  status: FollowUpState;
  createdAt: string;
  updatedAt: string;
}

export interface FollowUpViewModel extends FollowUpContextCapsule {
  privacyMode: PrivacyMode;
}

export interface IngestionImportResult {
  importedCount: number;
  dedupedCount: number;
  invalidCount: number;
  inboxDir: string;
  processedDir: string;
  invalidDir: string;
  followups: FollowUpViewModel[];
}

export type IngestionHealthStatus = "ready" | "paused" | "error";

export interface IngestionHealth {
  source: "file_drop";
  status: IngestionHealthStatus;
  paused: boolean;
  pendingDropCount: number;
  lastImportAt: string | null;
  lastImportedCount: number;
  lastDedupedCount: number;
  lastInvalidCount: number;
  lastError: string | null;
  inboxDir: string;
  processedDir: string;
  invalidDir: string;
  maxFileBytes: number;
}

export interface ManualFollowUpInput {
  title: string;
  waitingOn: string;
  summary?: string;
}
