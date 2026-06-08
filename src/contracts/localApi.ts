export interface LocalApiStatus {
  serverRunning: boolean;
  bindAddress: string;
  port: number;
  tokenConfigured: boolean;
  tokenEnvVar: string;
  maxBodyBytes: number;
  lastError: string | null;
}
