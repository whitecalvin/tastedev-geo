import "server-only";

// 앱 안 공지(규격 2-13)의 앱 서버 쪽 — 공지 목록 route 와 이미지 route 가 같은 캐시를 본다.
// 브라우저는 tastedev.net 을 직접 부르지 않는다: 목록은 앱 서버가 5분 캐시하고, 이미지는 그 목록에 있는 주소만
// 앱 서버가 받아(2MB · png/jpeg/webp 바이트 확인) 넘긴다. 보내는 것은 제품 · 언어 · User-Agent(TASTEGEO/<판>)뿐.
// 닫힌 망은 TASTEGEO_ANNOUNCEMENTS=0 으로 끈다(요청 없음). 기준 주소는 TASTEDEV_ANNOUNCEMENTS_URL.

import { APP_VERSION } from "@/lib/app-version";
import {
  API_URL,
  CACHE_MS,
  URL_ENV,
  announcementsCache,
  fetchAnnouncementImage,
  fetchAnnouncements,
  type Announcement,
  apiLocale,
  type ImageType,
} from "@/lib/announcements-core";

const cache = announcementsCache();
const USER_AGENT = `TASTEGEO/${APP_VERSION}`;
/** 이미지 캐시(주소마다, 최대 10개 — 공지는 5건까지라 넉넉하다). */
const IMAGE_CACHE_MAX = 10;
const images = new Map<string, { at: number; image: { type: ImageType; bytes: Uint8Array } | null }>();

export function announcementsDisabled(): boolean {
  return process.env.TASTEGEO_ANNOUNCEMENTS === "0";
}

/** 공지 목록(언어마다 5분 캐시). lang 은 화면 언어 — API 가 받는 언어(apiLocale)로 묶는다. 실패는 빈 목록. */
export function serverAnnouncements(lang: string = "ko"): Promise<Announcement[]> {
  const base = process.env[URL_ENV] || API_URL;
  const locale = apiLocale(lang);
  return cache.get(locale, () => fetchAnnouncements({ product: "tastegeo", lang: locale, userAgent: USER_AGENT, base }));
}

/** 받은 목록에 있는 공지의 이미지만 받는다(5분 캐시). 없거나 못 받으면 null. */
export async function serverAnnouncementImage(id: string, now: number = Date.now(), lang: string = "ko"): Promise<{ type: ImageType; bytes: Uint8Array } | null> {
  const item = (await serverAnnouncements(lang)).find((one) => one.id === id);
  if (!item?.imageUrl) return null;
  const hit = images.get(item.imageUrl);
  if (hit && now - hit.at < CACHE_MS) return hit.image;
  const image = await fetchAnnouncementImage(item.imageUrl, { userAgent: USER_AGENT });
  images.delete(item.imageUrl);
  images.set(item.imageUrl, { at: now, image });
  while (images.size > IMAGE_CACHE_MAX) {
    const oldest = images.keys().next().value;
    if (oldest === undefined) break;
    images.delete(oldest);
  }
  return image;
}

/** 시험용 — 캐시를 비운다. */
export function clearAnnouncementCachesForTest(): void {
  cache.clear();
  images.clear();
}
