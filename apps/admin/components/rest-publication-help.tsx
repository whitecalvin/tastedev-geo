'use client';

import { PublicationWizard } from '@/components/publication-wizard';
import type { Role } from '@/lib/auth/roles';

export function RestPublicationHelp({ role }: { role: Role }) {
  return <PublicationWizard role={role} samples />;
}
