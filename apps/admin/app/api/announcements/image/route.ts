// 앱 안 공지 이미지(규격 2-13) — GET /api/announcements/image?id=<공지 id>.
// 앱 서버가 받은 공지 목록에 있는 공지의 imageUrl 만 대신 받아 넘긴다(아무 주소나 받지 않는다). 2MB 까지,
// png · jpeg · webp 바이트를 확인한 것만. 로그인만(401), 꺼져 있으면(TASTEGEO_ANNOUNCEMENTS=0) 404, 없거나 못 받으면 404 —
// 화면은 그때 글만 보인다.

import { connection } from "next/server";

import { announcementsDisabled, serverAnnouncementImage } from "@/lib/announcements-server";
import { langOf } from "@/lib/i18n/server";
import { getAdminSession } from "@/lib/auth/session";
import { ID_MAX } from "@/lib/announcements-core";

export async function GET(request: Request): Promise<Response> {
  await connection();
  const session = await getAdminSession();
  if (!session) return new Response(null, { status: 401 });
  const id = new URL(request.url).searchParams.get("id")?.trim() ?? "";
  if (announcementsDisabled() || !id || id.length > ID_MAX) return new Response(null, { status: 404 });
  const image = await serverAnnouncementImage(id, Date.now(), langOf(request));
  if (!image) return new Response(null, { status: 404, headers: { "Cache-Control": "no-store" } });
  return new Response(image.bytes.slice().buffer, {
    headers: {
      "Content-Type": image.type,
      "Content-Length": String(image.bytes.byteLength),
      "Cache-Control": "private, max-age=3600",
      "X-Content-Type-Options": "nosniff",
      "Content-Security-Policy": "default-src 'none'; sandbox",
    },
  });
}
