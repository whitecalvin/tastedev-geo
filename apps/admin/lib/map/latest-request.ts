/** Cancellation saves work; identity checks also reject responses already being decoded. */
export function createLatestRequest() {
  let current: AbortController | null = null;
  return {
    begin() {
      current?.abort();
      const controller = new AbortController();
      current = controller;
      return { signal: controller.signal, isCurrent: () => current === controller && !controller.signal.aborted };
    },
    cancel() { current?.abort(); current = null; },
  };
}
