/** Shared by authorization and execution. Ambiguous flags never mean a safe check. */
export type StateRestoreMode = 'check' | 'restore' | 'invalid';

export function stateRestoreMode(search: string): StateRestoreMode {
  const flags = new URLSearchParams(search).getAll('dryRun');
  if (flags.length === 0) return 'restore';
  if (flags.length !== 1) return 'invalid';
  return flags[0] === 'true' ? 'check' : flags[0] === 'false' ? 'restore' : 'invalid';
}
