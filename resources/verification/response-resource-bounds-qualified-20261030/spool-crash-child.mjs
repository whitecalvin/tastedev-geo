import { revalidateResponse } from '../../../apps/admin/lib/servers/server-response-version.ts';
const response = await revalidateResponse(new Response('isolated-private-download'), async () => null, { policy: 'download', spoolRoot: process.argv[2], idleMs: 120_000 });
if (!response.body) throw Error('No staged body');
process.stdout.write('ready\n');
setInterval(() => {}, 1000);
