import type { Metadata } from 'next';
import { getAdminAuthConfig } from '@/lib/auth/config';
import { PASSWORD_MIN, readStoredPasswordHash } from '@/lib/auth/credentials';
import { requireAdminSession } from '@/lib/auth/session';
import { PageHeader } from '@/components/ui/page-header';
import { Section } from '@/components/ui/section';
import { Field, FieldGrid } from '@/components/ui/field-grid';
import { Notice } from '@/components/ui/notice';
import { PasswordForm } from '@/components/password-form';
import Link from 'next/link';
import { ROLE_LABEL, ROLE_TEXT } from '@/lib/auth/roles';
import { getT } from '@/lib/i18n/server';

export async function generateMetadata(): Promise<Metadata> {
  const t = await getT();
  return { title: t('관리자 계정') };
}
export const dynamic = 'force-dynamic';

export default async function AccountPage() {
  const t = await getT();
  const user = await requireAdminSession('/admin/system/account');
  const config = getAdminAuthConfig();
  const changed = readStoredPasswordHash(config.credentialsFile) !== null;
  const canChange = !user.sso && (!user.builtin || Boolean(config.credentialsFile));

  return (
    <div className="flex flex-col gap-8">
      <PageHeader eyebrow={t('시스템')} title={t('관리자 계정')} description={t('이 관리자 콘솔에 로그인하는 계정입니다. 비밀번호를 바꾸면 다른 브라우저의 로그인은 끝납니다.')} />
      <Section title={t('계정')}>
        <FieldGrid label={t('관리자 계정')}>
          <Field label={t('아이디')}><span className="font-mono">{user.username}</span></Field>
          <Field label={t('표시 이름')}>{user.displayName}</Field>
          <Field label={t('역할')}>{user.builtin ? t('주 관리자(admin.env)') : t(ROLE_LABEL[user.role])}<span className="mt-0.5 block text-xs text-muted">{t(ROLE_TEXT[user.role])}</span></Field>
          <Field label={t('비밀번호')}>{user.sso ? t('SSO — 회사 IdP 에서 관리') : !user.builtin ? t('운영자 계정 비밀번호') : changed ? t('화면에서 바꾼 비밀번호') : t('설치 때 만든 첫 비밀번호')}</Field>
        </FieldGrid>
        {user.role === 'admin' ? (
          <p className="mt-3 flex gap-4 text-sm">
            <Link href="/admin/system/users">{t('운영자 계정 관리')}</Link>
            <Link href="/admin/system/audit">{t('감사 기록')}</Link>
          </p>
        ) : null}
      </Section>
      <Section title={t('비밀번호 바꾸기')}>
        {canChange ? (
          <PasswordForm minLength={PASSWORD_MIN} />
        ) : (
          user.sso ? <p className="text-sm text-muted">{t('SSO 로 들어온 계정입니다. 비밀번호와 역할(그룹)은 회사 IdP 에서 바꿉니다 — 역할은 다음 로그인부터 듣습니다.')}</p> : <Notice tone="warning" title={t('이 설치에서는 화면에서 바꿀 수 없습니다')}>
            {t('TASTEGEO_ADMIN_CREDENTIALS_FILE 이 설정되지 않았습니다. 설치 스크립트를 다시 실행하면 admin.env 에 추가됩니다.')}</Notice>
        )}
      </Section>
    </div>
  );
}
