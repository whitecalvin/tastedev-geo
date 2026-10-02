import { requireAdminSession } from '@/lib/auth/session';
import { AdminShell } from '@/components/admin-shell';
import { AnnouncementFeed } from '@/components/announcements/announcement-feed';
import { AnnouncementOverlays } from '@/components/announcements/announcement-overlays';

export const dynamic = 'force-dynamic';

export default async function AdminLayout({ children }: { children: React.ReactNode }) {
  const user = await requireAdminSession('/admin/dashboard');
  return (
    <>
      <AdminShell user={{ displayName: user.displayName, username: user.username }}>{children}</AdminShell>
      {/* 앱 안 공지(규격 2-13) — 로그인한 화면에만. 피드는 그리는 것 없이 가져오기를 켜고, 겹쳐 뜨는 공지(토스트 · 팝업 · 아래 띠)는 셸 위에. */}
      <AnnouncementFeed />
      <AnnouncementOverlays />
    </>
  );
}
