/** One browser tab owns one queue. Never abort a cookie-writing request: even an
 * ignored response can still replace the browser's HttpOnly cookie. */
export function createSelectionQueue<T>(options: {
  current: () => string | null;
  write: (id: string | null) => Promise<void>;
  keepView?: (id: string, target: T) => boolean;
  pending: (id: string | null, keepView: boolean) => void;
  commit: (id: string, target: T) => void;
  fail: (error: unknown, blocked: boolean) => void;
}) {
  type Intent = { id: string; target: T; resolve: () => void };
  let latest: Intent | null = null;
  let running = false;
  let keepingView = false;
  async function drain() {
    running = true;
    const baseline = options.current();
    while (latest) {
      const intent = latest;
      let error: unknown;
      try {
        // Always write, including A -> B -> A and selecting the current ID.
        await options.write(intent.id);
      } catch (caught) { error = caught; }
      if (latest !== intent) { intent.resolve(); continue; }
      if (error !== undefined) {
        // A lost response is ambiguous. Restore the baseline before allowing
        // the old page to issue requests again; a failed restore stays blocked.
        let blocked = false;
        try { await options.write(baseline); } catch { blocked = true; }
        if (latest !== intent) { intent.resolve(); continue; }
        options.fail(error, blocked);
      } else {
        options.commit(intent.id, intent.target);
      }
      latest = null;
      options.pending(null, keepingView);
      intent.resolve();
    }
    running = false;
    keepingView = false;
  }
  return (id: string, target: T): Promise<void> => new Promise((resolve) => {
    // Coalesce intents not yet written, resolving their callers without effects.
    keepingView = (!running || keepingView) && id === options.current() && Boolean(options.keepView?.(id, target));
    latest?.resolve();
    latest = { id, target, resolve };
    options.pending(id, keepingView);
    if (!running) void drain();
  });
}
