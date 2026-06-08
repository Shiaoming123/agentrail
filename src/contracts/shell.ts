import type { PrivacyMode } from "./followup";

export interface ShellStatus {
  windowVisible: boolean;
  globalShortcut: string;
  trayEnabled: boolean;
  windowStateEnabled: boolean;
  privacyMode: PrivacyMode;
  ingestionPaused: boolean;
}
