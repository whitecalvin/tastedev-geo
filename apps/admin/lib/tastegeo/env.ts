import { z } from 'zod';

const environmentSchema = z.object({
  TASTEGEO_BASE_URL: z.string().url().default('http://127.0.0.1:8080'),
  TASTEGEO_AUTH_MODE: z.enum(['basic', 'bearer', 'none']).default('basic'),
  TASTEGEO_USERNAME: z.string().default('admin'),
  TASTEGEO_PASSWORD: z.string().default(''),
  TASTEGEO_BEARER_TOKEN: z.string().default(''),
  TASTEGEO_REQUEST_TIMEOUT_MS: z.coerce.number().int().min(500).max(120_000).default(10_000),
});

export type TasteGeoEnvironment = z.infer<typeof environmentSchema>;

let cachedEnvironment: TasteGeoEnvironment | undefined;

export function getTasteGeoEnvironment(): TasteGeoEnvironment {
  if (!cachedEnvironment) cachedEnvironment = environmentSchema.parse(process.env);
  return cachedEnvironment;
}

export function resetEnvironmentForTests(): void {
  cachedEnvironment = undefined;
}
