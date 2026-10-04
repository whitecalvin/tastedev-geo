import type { Metadata } from 'next';
import { redirect } from 'next/navigation';
import { getAdminSession } from '@/lib/auth/session';
import { safeReturnPath } from '@/lib/auth/navigation';
import { ThemeToggle } from '@/components/theme-toggle';
import { LanguagePicker } from '@/components/language-picker';
import { oidcConfig } from '@/lib/auth/oidc';
import { firstPasswordHint } from '@/lib/auth/first-password';
import { FirstPasswordHint } from '@/components/first-password-hint';
import { getT } from '@/lib/i18n/server';
import { k } from '@/lib/i18n/format';

export async function generateMetadata(): Promise<Metadata> {
  const t = await getT();
  return { title: t('로그인') };
}
export const dynamic = 'force-dynamic';

const errorMessages: Record<string, string> = {
  invalid: k('아이디 또는 비밀번호가 올바르지 않습니다.'),
  'rate-limited': k('로그인 시도가 너무 많습니다. 잠시 후 다시 시도하세요.'),
  configuration: k('관리자 인증 설정을 읽지 못했습니다. admin.env(개발은 .env.local)의 TASTEGEO_ADMIN_* 값을 확인하세요 — 서버 기록에 틀린 항목 이름이 남습니다.'),
  'sso-off': k('SSO 가 설정되지 않았습니다(TASTEGEO_OIDC_ISSUER · TASTEGEO_OIDC_CLIENT_ID).'),
  'sso-unavailable': k('회사 IdP 에 닿지 못했습니다. 잠시 뒤 다시 시도하거나 관리자에게 알리세요.'),
  'sso-state': k('SSO 로그인이 너무 오래 걸렸거나 다른 창에서 시작되었습니다. 다시 시도하세요.'),
  'sso-denied': k('회사 IdP 에서 로그인을 취소했거나 거부했습니다.'),
  'sso-role': k('이 회사 계정에는 TASTEGEO 관리 콘솔 역할(그룹)이 없습니다. 관리자에게 그룹을 요청하세요.'),
  'sso-failed': k('SSO 로그인을 마치지 못했습니다. 관리자가 서버 기록을 확인할 수 있습니다.'),
};

type LoginPageProps = {
  searchParams: Promise<{ error?: string; returnTo?: string }>;
};

/** 로그인 — tastedev-admin 로그인과 같은 꼴(셸 없이 가운데 한 장, 위 굵은 괘선). */
export default async function LoginPage({ searchParams }: LoginPageProps) {
  const t = await getT();
  const session = await getAdminSession();
  if (session) redirect('/admin/dashboard');

  const parameters = await searchParams;
  const returnTo = safeReturnPath(parameters.returnTo);
  const errorMessage = parameters.error && errorMessages[parameters.error] ? t(errorMessages[parameters.error]) : undefined;
  const sso = oidcConfig();
  // 설치본이고 첫 비밀번호를 아직 바꾸지 않았을 때만 — 이 장비의 운영체제에 맞는 확인 명령.
  const firstPassword = firstPasswordHint();

  return (
    <div className="flex min-h-dvh flex-col">
      <main className="flex flex-1 items-center justify-center px-4 py-12">
        <div className="w-full max-w-[25rem] border-t-4 border-line-strong bg-surface px-6 pt-8 pb-7 sm:border-x sm:border-b sm:border-x-line sm:border-b-line sm:px-9 sm:pt-10 sm:pb-9">
          {/* 브랜드 머리 — 마크(테마마다 하나만 보인다, app/shell.css) + 글자 TASTE·GEO + Admin. 셸 맨 위 줄의 상표와 같은 짝. */}
          {/* 언어 · 테마 — 상표 위 오른쪽 한 줄(상표와 한 줄에 두면 좁은 카드에서 겹친다). */}
          <div className="-mt-3 mb-4 flex items-center justify-end gap-1 sm:-mt-5"><LanguagePicker tall /><ThemeToggle /></div>
          <div className="flex items-start justify-between gap-3">
            <h1 className="flex items-center gap-3">
              {/* eslint-disable-next-line @next/next/no-img-element -- 정적 브랜드 이미지 */}
              <img src="/brand/mark-128-reverse.png" alt="" width={128} height={128} className="theme-dark-only size-11" />
              {/* eslint-disable-next-line @next/next/no-img-element -- 정적 브랜드 이미지 */}
              <img src="/brand/mark-128.png" alt="" width={128} height={128} className="theme-light-only size-11" />
              <span className="flex items-baseline gap-2">
                <span className="text-[26px] font-extrabold leading-none tracking-[-0.01em]">
                  TASTE<span className="text-[#469BEA]">GEO</span>
                </span>
                <span className="text-lg font-semibold leading-none text-muted">Admin</span>
              </span>
            </h1>
          </div>
          <p className="mt-5 border-b border-line pb-6 text-sm leading-relaxed text-muted">{t('공간정보 서버 운영자 전용입니다. 서버에 등록된 관리자 계정으로 로그인하세요.')}</p>
          {firstPassword ? <FirstPasswordHint hint={firstPassword} /> : null}

          <form action="/api/auth/login" method="post" className="mt-6 flex flex-col gap-4" aria-describedby={errorMessage ? 'login-error' : undefined}>
            <input type="hidden" name="returnTo" value={returnTo} />
            <label className="flex flex-col gap-1.5 text-[13px] font-semibold">
              {t('관리자 아이디')}<input name="username" type="text" autoComplete="username" required maxLength={160} autoFocus className="h-12 rounded-md border border-line bg-surface px-3 text-base font-normal focus:border-accent" />
            </label>
            <label className="flex flex-col gap-1.5 text-[13px] font-semibold">
              {t('비밀번호')}<input name="password" type="password" autoComplete="current-password" required maxLength={512} className="h-12 rounded-md border border-line bg-surface px-3 text-base font-normal focus:border-accent" />
            </label>
            {errorMessage ? <p id="login-error" role="alert" className="border border-danger/45 bg-danger-soft px-3 py-2 text-sm text-danger">{errorMessage}</p> : null}
            <button type="submit" className="mt-1 h-12 rounded-md bg-primary font-semibold text-on-primary">{t('로그인')}</button>
          </form>
          {sso ? (
            <div className="mt-5 flex flex-col gap-3">
              <p className="flex items-center gap-3 text-xs text-muted"><span className="h-px flex-1 bg-line" />{t('또는')}<span className="h-px flex-1 bg-line" /></p>
              <a href={`/api/auth/oidc/start?returnTo=${encodeURIComponent(returnTo)}`} className="flex h-12 items-center justify-center rounded-md border border-line font-semibold text-ink no-underline hover:border-line-strong hover:bg-head">{t(sso.label)}</a>
            </div>
          ) : null}
          <p className="mt-6 text-xs leading-relaxed text-muted">{t('서버 인증정보와 관리자 비밀번호는 브라우저에 저장하지 않습니다. 세션은 암호화된 HttpOnly 쿠키로만 유지합니다.')}</p>
        </div>
      </main>
    </div>
  );
}
