// 앱 안 공지(규격 2-13) — tastedev.net 의 GET /api/announcements?product=tastegeo&locale=ko 를 앱 서버가 대신 묻는다
// (브라우저가 밖으로 직접 나가지 않게, 5분 캐시 — lib/announcements-server). 보내는 것은 제품 · 언어 · User-Agent(TASTEGEO/<판>)뿐.
// 실패는 조용히 빈 목록 — 자체 호스팅 망에서 바깥 연결이 막혀도 된다. 닫힌 망은 TASTEGEO_ANNOUNCEMENTS=0 으로 끈다
// (그때는 `disabled: true` 를 함께 돌려 화면이 종 · 목록을 숨긴다). 사용자가 설정에서 "앱 안 공지 받기" 를 끄면
// 화면이 이 주소를 아예 부르지 않는다.
// 기준 주소는 TASTEDEV_ANNOUNCEMENTS_URL(시험 · 확인용)로 바꿀 수 있다.

import { connection } from "next/server";

import { announcementsDisabled, serverAnnouncements } from "@/lib/announcements-server";
import { getAdminSession } from "@/lib/auth/session";
import { getLang } from "@/lib/i18n/server";

export async function GET(): Promise<Response> {
  await connection();
  const session = await getAdminSession();
  if (!session) return Response.json({ announcements: [] }, { status: 401 });
  if (announcementsDisabled()) return Response.json({ announcements: [], disabled: true });
  // 화면 언어의 공지(API 가 받지 않는 언어는 영어).
  const announcements = await serverAnnouncements(await getLang());
  return Response.json({ announcements }, { headers: { "Cache-Control": "private, max-age=300" } });
}
