import 'server-only';

import { z } from 'zod';

const authEnvironmentSchema = z.object({
  TASTEGEO_ADMIN_USERNAME: z.string().trim().min(1).max(160),
  TASTEGEO_ADMIN_PASSWORD_HASH: z.string().min(1).max(2_048),
  TASTEGEO_ADMIN_SESSION_SECRET: z.string().min(32).max(4_096),
  TASTEGEO_ADMIN_DISPLAY_NAME: z.string().trim().min(1).max(160).default('TasteGeo 운영자'),
  TASTEGEO_ADMIN_SESSION_TTL_SECONDS: z.coerce.number().int().min(300).max(86_400).default(28_800),
  TASTEGEO_TRUST_PROXY: z.enum(['true', 'false']).default('false'),
  // 화면에서 바꾼 비밀번호의 해시를 둘 파일(lib/auth/credentials.ts). 없으면 비밀번호 바꾸기를 쓸 수 없다.
  TASTEGEO_ADMIN_CREDENTIALS_FILE: z.string().trim().max(1_024).optional(),
});

export type AdminAuthConfig = {
  username: string;
  passwordHash: string;
  sessionSecret: string;
  displayName: string;
  sessionTtlSeconds: number;
  trustProxy: boolean;
  credentialsFile: string | undefined;
};

let cachedConfig: AdminAuthConfig | undefined;

export function getAdminAuthConfig(): AdminAuthConfig {
  if (cachedConfig) return cachedConfig;
  const value = authEnvironmentSchema.parse(process.env);
  cachedConfig = {
    username: value.TASTEGEO_ADMIN_USERNAME,
    passwordHash: value.TASTEGEO_ADMIN_PASSWORD_HASH,
    sessionSecret: value.TASTEGEO_ADMIN_SESSION_SECRET,
    displayName: value.TASTEGEO_ADMIN_DISPLAY_NAME,
    sessionTtlSeconds: value.TASTEGEO_ADMIN_SESSION_TTL_SECONDS,
    trustProxy: value.TASTEGEO_TRUST_PROXY === 'true',
    credentialsFile: value.TASTEGEO_ADMIN_CREDENTIALS_FILE || undefined,
  };
  return cachedConfig;
}

export function resetAdminAuthConfigForTests(): void {
  cachedConfig = undefined;
}
