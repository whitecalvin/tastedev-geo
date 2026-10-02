import { requireAdminSession } from '@/lib/auth/session';
import { AdminShell } from '@/components/admin-shell';

export const dynamic = 'force-dynamic';

export default async function AdminLayout({ children }: { children: React.ReactNode }) {
  const user = await requireAdminSession('/admin/dashboard');
  return <AdminShell user={{ displayName: user.displayName, username: user.username }}>{children}</AdminShell>;
}
