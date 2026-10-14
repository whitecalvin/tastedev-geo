import { requireAdminSession } from '@/lib/auth/session';
import { RestApiHelp } from '@/components/rest-api-help';

export const metadata = { title: 'REST API 문서' };
export default async function Page() {
  const user = await requireAdminSession('/admin/help/rest-api');
  return <RestApiHelp role={user.role} />;
}
