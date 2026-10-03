import type { Metadata } from 'next';
import { redirect } from 'next/navigation';
import { getAdminSession } from '@/lib/auth/session';
import { safeReturnPath } from '@/lib/auth/navigation';
import { ThemeToggle } from '@/components/theme-toggle';

export const metadata: Metadata = { title: '로그인' };
export const dynamic = 'force-dynamic';

const errorMessages: Record<string, string> = {
  invalid: '아이디 또는 비밀번호가 올바르지 않습니다.',
  'rate-limited': '로그인 시도가 너무 많습니다. 잠시 후 다시 시도하세요.',
  configuration: '관리자 인증 설정을 읽지 못했습니다. admin.env(개발은 .env.local)의 TASTEGEO_ADMIN_* 값을 확인하세요 — 서버 기록에 틀린 항목 이름이 남습니다.',
};

type LoginPageProps = {
  searchParams: Promise<{ error?: string; returnTo?: string }>;
};

/** 로그인 — tastedev-admin 로그인과 같은 꼴(셸 없이 가운데 한 장, 위 굵은 괘선). */
export default async function LoginPage({ searchParams }: LoginPageProps) {
  const session = await getAdminSession();
  if (session) redirect('/admin/dashboard');

  const parameters = await searchParams;
  const returnTo = safeReturnPath(parameters.returnTo);
  const errorMessage = parameters.error ? errorMessages[parameters.error] : undefined;

  return (
    <div className="flex min-h-dvh flex-col">
      <main className="flex flex-1 items-center justify-center px-4 py-12">
        <div className="w-full max-w-[25rem] border-t-4 border-line-strong bg-surface px-6 pt-8 pb-7 sm:border-x sm:border-b sm:border-x-line sm:border-b-line sm:px-9 sm:pt-10 sm:pb-9">
          {/* 브랜드 머리 — 마크(테마마다 하나만 보인다, app/shell.css) + 글자 TASTE·GEO + Admin. 셸 맨 위 줄의 상표와 같은 짝. */}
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
            <ThemeToggle />
          </div>
          <p className="mt-5 border-b border-line pb-6 text-sm leading-relaxed text-muted">공간정보 서버 운영자 전용입니다. 서버에 등록된 관리자 계정으로 로그인하세요.</p>

          <form action="/api/auth/login" method="post" className="mt-6 flex flex-col gap-4" aria-describedby={errorMessage ? 'login-error' : undefined}>
            <input type="hidden" name="returnTo" value={returnTo} />
            <label className="flex flex-col gap-1.5 text-[13px] font-semibold">
              관리자 아이디
              <input name="username" type="text" autoComplete="username" required maxLength={160} autoFocus className="h-12 rounded-md border border-line bg-surface px-3 text-base font-normal focus:border-accent" />
            </label>
            <label className="flex flex-col gap-1.5 text-[13px] font-semibold">
              비밀번호
              <input name="password" type="password" autoComplete="current-password" required maxLength={512} className="h-12 rounded-md border border-line bg-surface px-3 text-base font-normal focus:border-accent" />
            </label>
            {errorMessage ? <p id="login-error" role="alert" className="border border-danger/45 bg-danger-soft px-3 py-2 text-sm text-danger">{errorMessage}</p> : null}
            <button type="submit" className="mt-1 h-12 rounded-md bg-primary font-semibold text-on-primary">로그인</button>
          </form>
          <p className="mt-6 text-xs leading-relaxed text-muted">서버 인증정보와 관리자 비밀번호는 브라우저에 저장하지 않습니다. 세션은 암호화된 HttpOnly 쿠키로만 유지합니다.</p>
        </div>
      </main>
    </div>
  );
}
