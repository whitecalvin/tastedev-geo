export type ApiErrorBody = {
  status: number;
  code: string;
  message: string;
  details: string[];
  requestId?: string;
};

export type NamedResource = {
  name: string;
  href?: string;
  [key: string]: unknown;
};

export type HealthState = 'healthy' | 'degraded' | 'offline' | 'unknown';

export type DashboardSnapshot = {
  state: HealthState;
  live: boolean;
  ready: boolean;
  responseTimeMs: number | null;
  version: string;
  build: string;
  counts: Record<'workspaces' | 'datastores' | 'layers' | 'styles', number | null>;
  services: Array<{ id: string; label: string; state: HealthState; detail: string }>;
  metrics: Array<{ name: string; value: number; unit?: string }>;
  system: unknown;
  error?: ApiErrorBody;
  checkedAt: string;
  /** 이 상태를 물은 서버(지금 고른 연결). */
  server: { id: string; name: string; kind: 'tastegeo' | 'geoserver'; baseUrl: string };
};
