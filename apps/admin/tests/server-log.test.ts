import assert from 'node:assert/strict';
import { describe, it } from 'node:test';
import { appendLines, linesToText, logQuery, logQueryProblem, parseLogPage, type LogLine } from '@/lib/tastegeo/server-log';

const line = (seq: number, message = `line ${seq}`): LogLine => ({ seq, timeMs: 0, level: 'info', kind: 'server', message, requestId: null });

describe('server log', () => {
  it('parses the /admin/logs page and skips broken lines', () => {
    const page = parseLogPage({
      entries: [
        { seq: 7, time_ms: 1_700_000_000_000, level: 'warn', kind: 'request', message: 'WFS GetFeature 404 3.0ms', request_id: 'r-7' },
        { seq: 'x' },
        { seq: 8, level: 'loud', message: 'odd level' },
      ],
      last_seq: 8, capacity: 5000, truncated: false,
    });
    assert.ok(page);
    assert.equal(page.lines.length, 2);
    assert.equal(page.lines[0].requestId, 'r-7');
    assert.equal(page.lines[1].level, 'info');
    assert.equal(page.lastSeq, 8);
    assert.equal(parseLogPage({ entries: 'no' }), null);
  });

  it('asks only what changed and lets through only known query keys', () => {
    assert.equal(logQuery({ level: 'info', text: '' }, null), 'limit=500');
    assert.equal(logQuery({ level: 'warn', text: ' GetMap ' }, 12, 100), 'after=12&level=warn&q=GetMap&limit=100');
    assert.equal(logQueryProblem(new URLSearchParams('after=3&level=error&q=x&limit=10')), null);
    assert.ok(logQueryProblem(new URLSearchParams('after=-1')));
    assert.ok(logQueryProblem(new URLSearchParams('level=debug')));
    assert.ok(logQueryProblem(new URLSearchParams('path=/etc/passwd')));
  });

  it('appends new lines once and keeps a bounded view', () => {
    const shown = [line(1), line(2)];
    assert.deepEqual(appendLines(shown, [line(2), line(3)]).map((one) => one.seq), [1, 2, 3]);
    assert.equal(appendLines(shown, [line(1)]), shown);
    assert.deepEqual(appendLines(shown, [line(3), line(4)], 3).map((one) => one.seq), [2, 3, 4]);
    assert.match(linesToText([{ ...line(1, 'started'), requestId: 'r-1' }]), /INFO {2}server {2}started \[r-1\]\n$/);
  });
});
