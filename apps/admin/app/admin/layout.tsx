import { requireAdminSession } from '@/lib/auth/session';
import { AdminShell } from '@/components/admin-shell';
import { getServerStore, selectedServerId } from '@/lib/servers/active';
import { toView } from '@/lib/servers/connections';
import { AnnouncementFeed } from '@/components/announcements/announcement-feed';
import { AnnouncementOverlays } from '@/components/announcements/announcement-overlays';
import { EditSessionProvider } from '@/components/edit-session';
import { draftOwner } from '@/lib/auth/draft-owner';
import { roleAtLeast } from '@/lib/auth/roles';

export const dynamic = 'force-dynamic';

export default async function AdminLayout({ children }: { children: React.ReactNode }) {
  const user = await requireAdminSession('/admin/dashboard');
  // 연결 목록을 첫 화면에 실어 보낸다(서버에는 묻지 않는다 — 저장된 목록만).
  const store = getServerStore();
  const servers = store.list().map(toView);
  const selected = await selectedServerId();
  const initialServers = { servers, activeId: selected && servers.some((one) => one.id === selected) ? selected : null, editable: store.editable && roleAtLeast(user.role, 'admin') };
  return (
    <>
      <EditSessionProvider role={user.role} key={draftOwner(user.userId, process.env.TASTEGEO_OIDC_ISSUER)} owner={draftOwner(user.userId, process.env.TASTEGEO_OIDC_ISSUER)}>
        <AdminShell user={{ displayName: user.displayName, username: user.username, role: user.role }} initialServers={initialServers}>{children}</AdminShell>
      </EditSessionProvider>
      {/* 앱 안 공지(규격 2-13) — 로그인한 화면에만. 피드는 그리는 것 없이 가져오기를 켜고, 겹쳐 뜨는 공지(토스트 · 팝업 · 아래 띠)는 셸 위에. */}
      <AnnouncementFeed />
      <AnnouncementOverlays />
    </>
  );
}
