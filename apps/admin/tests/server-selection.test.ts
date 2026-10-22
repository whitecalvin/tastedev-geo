import assert from 'node:assert/strict';
import { test } from 'node:test';
import { createSelectionQueue } from '../lib/servers/selection';

const tick = () => new Promise<void>((resolve) => setImmediate(resolve));

test('same-connection navigation retains its view but still confirms the cookie', async () => {
  const f = fixture(); const done = f.choose('a', 'namespaces');
  assert.deepEqual(f.kept, [true]);
  assert.deepEqual(f.writes.map((x) => x.id), ['a']);
  assert.deepEqual(f.commits, []);
  f.writes[0].resolve(); await done;
  assert.deepEqual(f.commits, ['namespaces']);
});

test('rapid same-connection choices retain the view and commit only the last page', async () => {
  const f = fixture(); const first = f.choose('a', 'workspaces'); const last = f.choose('a', 'namespaces');
  assert.deepEqual(f.kept, [true, true]);
  f.writes[0].resolve(); await tick(); f.writes[1].resolve(); await Promise.all([first, last]);
  assert.deepEqual(f.commits, ['namespaces']);
});

test('a cross-connection intent disables retained presentation for the entire pending wave', async () => {
  const f = fixture(); const jobs = [f.choose('a', 'first'), f.choose('b', 'other'), f.choose('a', 'last')];
  assert.deepEqual(f.kept, [true, false, false]);
  f.writes[0].resolve(); await tick(); f.writes[1].resolve(); await Promise.all(jobs);
  assert.deepEqual(f.kept, [true, false, false, false]);
  const next = f.choose('a', 'next'); assert.equal(f.kept.at(-1), true);
  f.writes[2].resolve(); await next;
});

test('refresh-only selections retain the blocking presentation even on the current connection', async () => {
  const f = fixture(); const done = f.choose('a', 'refresh');
  assert.deepEqual(f.kept, [false]); f.writes[0].resolve(); await done;
});
function fixture(initial: string | null = 'a') {
  let active = initial;
  const writes: Array<{ id: string | null; resolve: () => void; reject: (error: Error) => void }> = [];
  const commits: string[] = [];
  const failures: boolean[] = [];
  const pending: Array<string | null> = [];
  const kept: boolean[] = [];
  const choose = createSelectionQueue<string>({
    current: () => active,
    write: (id) => new Promise<void>((resolve, reject) => writes.push({ id, resolve, reject })),
    keepView: (_id, target) => target !== 'refresh',
    pending: (id, keepView) => { pending.push(id); kept.push(keepView); },
    commit: (id, target) => { active = id; commits.push(target); },
    fail: (_error, blocked) => failures.push(blocked),
  });
  return { choose, writes, commits, failures, pending, kept, active: () => active };
}

test('selection commits only after cookie-writing response completes', async () => {
  const f = fixture(); const done = f.choose('b', 'b-page');
  assert.equal(f.active(), 'a'); assert.deepEqual(f.commits, []);
  f.writes[0].resolve(); await done;
  assert.equal(f.active(), 'b'); assert.deepEqual(f.commits, ['b-page']);
  assert.equal(f.pending.at(-1), null);
});

test('A -> B -> A serializes the final A cookie write, suppressing intermediate navigation', async () => {
  const f = fixture(); const b = f.choose('b', 'b-page'); const a = f.choose('a', 'a-page');
  assert.deepEqual(f.writes.map((x) => x.id), ['b']);
  f.writes[0].resolve(); await tick();
  assert.deepEqual(f.writes.map((x) => x.id), ['b', 'a']); assert.deepEqual(f.commits, []);
  f.writes[1].resolve(); await Promise.all([b, a]);
  assert.deepEqual(f.commits, ['a-page']); assert.equal(f.active(), 'a');
});

test('queued requests coalesce to the most recent target and page', async () => {
  const f = fixture(); const jobs = [f.choose('b', 'old'), f.choose('c', 'skip'), f.choose('b', 'latest')];
  f.writes[0].resolve(); await tick();
  assert.deepEqual(f.writes.map((x) => x.id), ['b', 'b']);
  f.writes[1].resolve(); await Promise.all(jobs); assert.deepEqual(f.commits, ['latest']);
});

test('lost response restores baseline before returning the old page to use', async () => {
  const f = fixture(); const done = f.choose('b', 'b');
  f.writes[0].reject(new Error('lost response')); await tick();
  assert.deepEqual(f.writes.map((x) => x.id), ['b', 'a']); assert.deepEqual(f.failures, []);
  f.writes[1].resolve(); await done;
  assert.equal(f.active(), 'a'); assert.deepEqual(f.commits, []); assert.deepEqual(f.failures, [false]);
});

test('failure after intermediate success restores the original baseline', async () => {
  const f = fixture(); const b = f.choose('b', 'b'); const c = f.choose('c', 'c');
  f.writes[0].resolve(); await tick(); f.writes[1].reject(new Error('deleted')); await tick();
  assert.deepEqual(f.writes.map((x) => x.id), ['b', 'c', 'a']);
  f.writes[2].resolve(); await Promise.all([b, c]); assert.equal(f.active(), 'a'); assert.deepEqual(f.commits, []);
});

test('failed rollback blocks stale data and a subsequent selection can recover', async () => {
  const f = fixture(); const failed = f.choose('b', 'b');
  f.writes[0].reject(new Error('expired')); await tick(); f.writes[1].reject(new Error('expired')); await failed;
  assert.deepEqual(f.failures, [true]); assert.equal(f.active(), 'a');
  const retry = f.choose('c', 'c'); f.writes[2].resolve(); await retry; assert.equal(f.active(), 'c');
});

test('initial unselected connection restores a cleared cookie', async () => {
  const f = fixture(null); const done = f.choose('b', 'b');
  f.writes[0].reject(new Error('network')); await tick(); assert.equal(f.writes[1].id, null);
  f.writes[1].resolve(); await done; assert.equal(f.active(), null);
});

test('a choice made during rollback waits for that cookie write before continuing', async () => {
  const f = fixture(); const b = f.choose('b', 'b');
  f.writes[0].reject(new Error('lost')); await tick(); const c = f.choose('c', 'c');
  assert.equal(f.writes.length, 2); f.writes[1].resolve(); await tick();
  assert.deepEqual(f.writes.map((x) => x.id), ['b', 'a', 'c']);
  f.writes[2].resolve(); await Promise.all([b, c]); assert.deepEqual(f.commits, ['c']); assert.deepEqual(f.failures, []);
});
