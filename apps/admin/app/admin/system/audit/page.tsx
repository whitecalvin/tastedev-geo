import type { Metadata } from 'next';
import { requireAdminSession } from '@/lib/auth/session';
import { AuditLog } from '@/components/audit-log';
import { Notice } from '@/components/ui/notice';

export const metadata: Metadata = { title: '감사 기록' };
export const dynamic = 'force-dynamic';

export default async function Page() {
  const user = await requireAdminSession('/admin/system/audit');
  if (user.role !== 'admin') return <Notice tone="warning" title="관리자만 볼 수 있습니다">감사 기록은 관리자 역할만 봅니다.</Notice>;
  return <AuditLog />;
}
