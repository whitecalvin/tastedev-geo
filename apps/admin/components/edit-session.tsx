'use client';

import { createContext, useCallback, useContext, useEffect, useState } from 'react';
import type { Role } from '@/lib/auth/roles';
import { loginPath } from '@/lib/auth/navigation';

type EditSession = { owner: string; role: Role; check: () => Promise<boolean>; expired: () => void };
const Context = createContext<EditSession | null>(null);

/** Do not display an old account's work while another tab has changed the cookie. */
export function EditSessionProvider({ owner, role, children }: { owner: string; role: Role; children: React.ReactNode }) {
  const [valid, setValid] = useState(true);
  const expired = useCallback(() => {
    setValid(false);
    window.location.assign(loginPath(window.location.pathname + window.location.search));
  }, []);
  const check = useCallback(async () => {
    try {
      const response = await fetch('/api/auth/identity', { cache: 'no-store' });
      if (response.status === 401) { expired(); return false; }
      if (!response.ok) return false;
      const identity = await response.json() as { owner?: string };
      if (identity.owner !== owner) { setValid(false); window.location.reload(); return false; }
      return true;
    } catch { return false; }
  }, [owner, expired]);
  useEffect(() => {
    const verify = () => { if (document.visibilityState === 'visible') void check(); };
    const timer = window.setInterval(verify, 15_000);
    window.addEventListener('focus', verify);
    document.addEventListener('visibilitychange', verify);
    return () => { window.clearInterval(timer); window.removeEventListener('focus', verify); document.removeEventListener('visibilitychange', verify); };
  }, [check]);
  return <Context.Provider value={{ owner, role, check, expired }}>{valid ? children : null}</Context.Provider>;
}

export function useEditSession(): EditSession {
  const value = useContext(Context);
  if (!value) throw new Error('Edit session provider is required');
  return value;
}
