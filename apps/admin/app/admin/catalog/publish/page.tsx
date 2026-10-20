import { requireAdminSession } from '@/lib/auth/session';
import { PublicationWizard } from '@/components/publication-wizard';

export const metadata = { title: '레이어 발행 마법사' };
export default async function Page() {
  const user = await requireAdminSession('/admin/catalog/publish');
  return <PublicationWizard role={user.role} />;
}
