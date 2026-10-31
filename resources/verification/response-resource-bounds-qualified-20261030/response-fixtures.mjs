const { gzipSync } = await import('node:zlib');
let responseProbe = { kind: 'native' }, outputBrowser;
async function sendFixture(res, size, value = 0x5a) {
  const chunk = Buffer.alloc(65536, value);
  while (size && !res.destroyed) {
    const count = Math.min(chunk.length, size); size -= count;
    if (!res.write(chunk.subarray(0, count))) await new Promise(resolve => {
      const done = () => { res.off('drain', done); res.off('close', done); resolve(); };
      res.once('drain', done); res.once('close', done);
    });
  }
  if (!res.destroyed) res.end();
}
async function responseFixture(req, res) {
  const probe = responseProbe;
  if (probe.kind === 'native' || probe.kind === 'commit-overflow') return false;
  if (probe.kind === 'declared' || probe.kind === 'download-declared') {
    res.writeHead(200, { 'content-type': 'application/json', 'content-length': String(probe.size) }); res.flushHeaders();
  } else if (probe.kind === 'gzip' || probe.kind === 'gzip-large') {
    const data = probe.kind === 'gzip' ? Buffer.from('{"workspaces":{"workspace":[]}}') : Buffer.alloc(16 * 1024 * 1024 + 1, 32);
    const compressed = gzipSync(data);res.writeHead(200, { 'content-type': 'application/json', 'content-encoding': 'gzip', 'content-length': String(compressed.length) });res.end(compressed);
  } else if (probe.kind === 'truncated') {
    res.writeHead(200, { 'content-length': '100' });res.end('short');
  } else if (probe.kind === 'slow') {
    res.writeHead(200, { 'content-type': 'application/json' });res.flushHeaders();
  } else if (probe.kind === 'held') {
    res.writeHead(200, { 'content-type': 'application/octet-stream' });res.write('old');probe.seen();await probe.release;
    if (!res.destroyed) res.end('data');
  } else {
    if (probe.kind === 'download') probe.identitySeen = req.headers['accept-encoding'] === 'identity';
    const headers = { 'content-type': probe.kind === 'download' ? 'application/octet-stream' : 'application/json' };
    if (probe.kind === 'attachment') { headers['content-type'] = 'application/zip';headers['content-disposition'] = 'attachment; filename=unsafe.zip'; }
    if (probe.kind === 'range') { headers['content-range'] = 'bytes 11-29/30';headers['accept-ranges'] = 'bytes';headers['content-length'] = '19'; }
    res.writeHead(probe.kind === 'error' ? 403 : probe.kind === 'range' ? 206 : 200, headers);
    await sendFixture(res, probe.size, probe.kind === 'document-exact' ? 32 : 0x5a);
  }
  return true;
}
