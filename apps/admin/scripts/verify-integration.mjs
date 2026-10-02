const baseUrl = process.env.TASTEGEO_BASE_URL;
if (!baseUrl) {
  console.error('TASTEGEO_BASE_URL is required for opt-in integration verification.');
  process.exit(2);
}

const headers = { accept: 'application/json,text/plain' };
if (process.env.TASTEGEO_AUTH_MODE === 'bearer' && process.env.TASTEGEO_BEARER_TOKEN) {
  headers.authorization = `Bearer ${process.env.TASTEGEO_BEARER_TOKEN}`;
} else if (process.env.TASTEGEO_AUTH_MODE === 'basic' && process.env.TASTEGEO_PASSWORD) {
  headers.authorization = `Basic ${Buffer.from(`${process.env.TASTEGEO_USERNAME ?? 'admin'}:${process.env.TASTEGEO_PASSWORD}`).toString('base64')}`;
}

const checks = ['/health/live', '/health/ready', '/rest/about/version.json', '/rest/workspaces.json'];
let failed = 0;
for (const path of checks) {
  try {
    const response = await fetch(new URL(path, baseUrl), { headers, redirect: 'manual', signal: AbortSignal.timeout(10_000) });
    const ok = response.ok;
    console.log(`${ok ? 'PASS' : 'FAIL'} ${path} HTTP ${response.status}`);
    if (!ok) failed += 1;
  } catch {
    console.log(`FAIL ${path} unavailable`);
    failed += 1;
  }
}
process.exitCode = failed ? 1 : 0;
