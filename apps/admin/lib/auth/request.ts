import 'server-only';

import type { NextRequest } from 'next/server';

const WINDOW_MS = 15 * 60 * 1_000;
const MAX_FAILURES = 5;
const MAX_TRACKED_CLIENTS = 1_024;
const attempts = new Map<string, { failures: number; resetAt: number }>();

export function hasSameOrigin(request: NextRequest): boolean {
  const origin = request.headers.get('origin');
  const host = request.headers.get('host');
  if (!origin || !host) return false;

  const trustProxy = trustProxyHeaders();

  const expectedHost = trustProxy
    ? firstForwardedValue(request.headers.get('x-forwarded-host')) || host
    : host;
  const expectedProtocol = trustProxy
    ? firstForwardedValue(request.headers.get('x-forwarded-proto')) || request.nextUrl.protocol.slice(0, -1)
    : request.nextUrl.protocol.slice(0, -1);

  try {
    const originUrl = new URL(origin);
    return originUrl.host === expectedHost && originUrl.protocol === `${expectedProtocol}:`;
  } catch {
    return false;
  }
}

export function loginAttemptKey(request: NextRequest): string {
  if (!trustProxyHeaders()) return 'single-instance';
  const forwarded = request.headers.get('x-forwarded-for');
  return forwarded?.split(',')[0]?.trim() || 'unknown-proxy-client';
}

export function isLoginRateLimited(key: string, now = Date.now()): boolean {
  pruneAttempts(now);
  const current = attempts.get(key);
  return Boolean(current && current.resetAt > now && current.failures >= MAX_FAILURES);
}

export function recordLoginFailure(key: string, now = Date.now()): void {
  const current = attempts.get(key);
  if (!current || current.resetAt <= now) {
    if (attempts.size >= MAX_TRACKED_CLIENTS) {
      const oldestKey = attempts.keys().next().value;
      if (oldestKey) attempts.delete(oldestKey);
    }
    attempts.set(key, { failures: 1, resetAt: now + WINDOW_MS });
    return;
  }
  current.failures += 1;
}

export function clearLoginFailures(key: string): void {
  attempts.delete(key);
}

function pruneAttempts(now: number): void {
  if (attempts.size < MAX_TRACKED_CLIENTS) return;
  for (const [key, value] of attempts) {
    if (value.resetAt <= now) attempts.delete(key);
  }
}

function firstForwardedValue(value: string | null): string {
  return value?.split(',')[0]?.trim().toLowerCase() ?? '';
}

function trustProxyHeaders(): boolean {
  return process.env.TASTEGEO_TRUST_PROXY === 'true';
}
