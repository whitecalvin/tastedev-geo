import type { Metadata } from 'next';
import { requireAdminSession } from '@/lib/auth/session';
import { Operators } from '@/components/operators';
import { Notice } from '@/components/ui/notice';

export const metadata: Metadata = { title: '운영자 계정' };
export const dynamic = 'force-dynamic';

export default async function Page() {
  const user = await requireAdminSession('/admin/system/users');
  if (user.role !== 'admin') return <Notice tone="warning" title="관리자만 볼 수 있습니다">운영자 계정은 관리자 역할만 다룹니다.</Notice>;
  return <Operators me={user.username} />;
}
