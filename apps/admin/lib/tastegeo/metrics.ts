export function parsePrometheusMetrics(source: string): Array<{ name: string; value: number }> {
  const accepted = new Map<string, number>();
  for (const line of source.split(/\r?\n/)) {
    if (!line || line.startsWith('#')) continue;
    const match = line.match(/^([a-zA-Z_:][a-zA-Z0-9_:]*)(?:\{[^}]*\})?\s+(-?(?:\d+(?:\.\d+)?|\.\d+)(?:[eE][+-]?\d+)?)$/);
    if (!match) continue;
    const value = Number(match[2]);
    if (!Number.isFinite(value)) continue;
    accepted.set(match[1], (accepted.get(match[1]) ?? 0) + value);
  }
  return [...accepted.entries()].slice(0, 12).map(([name, value]) => ({ name, value }));
}
