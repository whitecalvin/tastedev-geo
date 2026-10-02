export function JsonViewer({ value, className = '' }: { value: unknown; className?: string }) {
  return <pre className={`overflow-auto border border-line bg-[var(--bg-deep)] p-3 font-mono text-xs leading-6 text-[var(--ink-soft)] ${className}`}>{JSON.stringify(value, null, 2)}</pre>;
}
