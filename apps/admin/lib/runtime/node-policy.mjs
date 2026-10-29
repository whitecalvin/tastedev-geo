// Security baseline includes the October 2026 Node.js fixes; no environment bypass.
export const nodeRange = '>=24.22.2 <25';

export function assertNodeRuntime(version = process.versions.node) {
  const match = /^v?(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)$/.exec(version);
  if (!match || Number(match[1]) !== 24 ||
      Number(match[2]) < 22 || (Number(match[2]) === 22 && Number(match[3]) < 2)) {
    throw new Error(`TASTEGEO requires Node.js ${nodeRange}; found ${version}. Update the runtime before starting Admin.`);
  }
}
