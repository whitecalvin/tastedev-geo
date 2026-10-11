import type { Metadata } from 'next';
import { getT } from '@/lib/i18n/server';
import { SystemPanel } from '@/components/system-panel';
import { LayerRules } from '@/components/layer-rules';
import { SecurityDirectory } from '@/components/security-directory';
import { JwtSettingsPanel } from '@/components/jwt-settings';

// 보안 — 카탈로그 접근 모드 · 역할(위), 사용자 · 그룹 · 역할, SSO(JWT), 데이터 접근 규칙(아래).
export default function Page() { return <div className="flex flex-col gap-8"><SystemPanel section="security" /><SecurityDirectory /><JwtSettingsPanel /><LayerRules /></div>; }

export async function generateMetadata(): Promise<Metadata> {
  const t = await getT();
  return { title: t('보안') };
}
