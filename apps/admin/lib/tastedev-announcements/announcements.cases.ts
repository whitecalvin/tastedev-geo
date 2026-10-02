// 앱 안 공지 공통 모듈의 시험 사례 — 앱마다 제 시험 도구(node --test · vitest)로 돌립니다.
//
// 이 파일은 시험 도구를 모릅니다: `announcementCases(순수 모듈, 화면 모듈)` 이 [이름, 함수] 목록을 돌려주고, 앱의 작은 시험 파일이
// 그것을 `test(이름, 함수)` 로 등록합니다. 단언은 node:assert 입니다(두 도구 모두에서 돕니다).
// 네트워크에 나가지 않습니다 — 가져오기는 가짜 fetch 로 봅니다.

import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { createElement } from "react";
import { renderToStaticMarkup } from "react-dom/server";

import type * as Module from "./announcements.ts";
import type * as View from "./announcements-view.ts";

type Case = { name: string; run: () => void | Promise<void> };

const FIXTURE = {
  announcements: [
    {
      id: "u1",
      level: "urgent",
      title: "서버 점검 안내",
      body: "오늘 밤 23시부터 30분 동안 다운로드가 멈춥니다.\n앱은 그대로 쓸 수 있습니다.",
      url: "https://tastedev.net/support",
      locale: "ko",
      startsAt: "2026-09-25T14:00:00.000Z",
      endsAt: "2026-09-25T15:00:00.000Z",
    },
    { id: "p1", level: "update", title: "새 판", body: "", url: null, locale: "ko", startsAt: null, endsAt: null },
    { id: "i1", level: "info", title: "안내", body: null, url: "http://insecure.example", locale: "en" },
  ],
};

function fakeFetch(answer: { ok: boolean; text: string } | Error): typeof fetch {
  return (async () => {
    if (answer instanceof Error) throw answer;
    return { ok: answer.ok, text: async () => answer.text } as Response;
  }) as unknown as typeof fetch;
}

export function announcementCases(m: typeof Module, v: typeof View): Case[] {
  return [
    {
      name: "응답을 읽고 서버 순서를 지킨다",
      run: () => {
        const a = m.parseAnnouncements(FIXTURE);
        assert.deepEqual(a.map((x) => x.id), ["u1", "p1", "i1"]);
        assert.equal(a[0]?.level, "urgent");
        assert.ok(a[0]?.body.includes("\n"));
        assert.equal(a[0]?.url, "https://tastedev.net/support");
        assert.equal(a[0]?.startsAt, "2026-09-25T14:00:00.000Z");
        assert.equal(a[1]?.url, null);
        assert.equal(a[2]?.body, "");
        assert.equal(a[2]?.url, null, "http:// 주소는 버린다");
        assert.equal(a[2]?.locale, "en");
      },
    },
    {
      name: "잘못된 입력은 버린다",
      run: () => {
        for (const bad of ["", "not json", "[]", "{}", '{"announcements":{}}', '{"announcements":null}', '{"error":"unknown_product"}']) {
          assert.deepEqual(m.parseAnnouncementsText(bad), [], bad);
        }
        const mixed = m.parseAnnouncements({
          announcements: [
            { level: "info", title: "id 없음" },
            { id: "", level: "info", title: "빈 id" },
            { id: "a", level: "weird", title: "모르는 등급" },
            { id: "b", level: "info", title: "   " },
            { id: "c", level: "info", title: "본문이 수", body: 3 },
            { id: "d", level: "info", title: 7 },
            { id: "e", level: "INFO", title: " 줄\n바꿈 제목 ", url: "javascript:alert(1)" },
            { id: "e", level: "urgent", title: "같은 id" },
            { id: "f", level: "update", title: "주소 빈칸", url: "https://a b" },
            { id: "g", level: "update", title: "대문자 주소", url: "HTTPS://tastedev.net/x" },
            "문자열",
            42,
          ],
        });
        assert.deepEqual(mixed.map((x) => x.id), ["e", "f", "g"]);
        assert.equal(mixed[0]?.title, "줄 바꿈 제목");
        assert.equal(mixed[0]?.level, "info");
        assert.equal(mixed[0]?.url, null);
        assert.equal(mixed[1]?.url, null);
        assert.equal(mixed[2]?.url, "HTTPS://tastedev.net/x");
        const crlf = m.parseAnnouncements({ announcements: [{ id: "x", level: "info", title: "t", body: "하나\r\n둘\r\n" }] });
        assert.equal(crlf[0]?.body, "하나\n둘");
      },
    },
    {
      name: "최대 5건",
      run: () => {
        const many = { announcements: Array.from({ length: 9 }, (_, i) => ({ id: `n${i}`, level: "info", title: `공지 ${i}` })) };
        const a = m.parseAnnouncements(many);
        assert.equal(a.length, m.MAX_ITEMS);
        assert.equal(a[0]?.id, "n0");
        assert.equal(a[4]?.id, "n4");
      },
    },
    {
      name: "앱 25개 언어를 API 언어로",
      run: () => {
        const app = ["ko", "en", "de", "es", "fr", "it", "pt", "ja", "zh", "zh_hant", "cs", "da", "el", "fi", "hu", "id", "nb", "nl", "pl", "ro", "ru", "sv", "tr", "uk", "vi"];
        const want = ["ko", "en", "de", "es", "fr", "it", "pt", "ja", "zh", "zh-hant", ...Array(15).fill("en")];
        assert.deepEqual(app.map(m.apiLocale), want);
        assert.equal(m.apiLocale("zh-TW"), "zh-hant");
        assert.equal(m.apiLocale("zh-CN"), "zh");
        assert.equal(m.apiLocale("pt-BR"), "pt");
        assert.equal(m.apiLocale("KO"), "ko");
        assert.equal(m.apiLocale(""), "en");
      },
    },
    {
      name: "요청 주소에는 제품과 언어만",
      run: () => {
        assert.equal(m.requestUrl("TasteMail", "ko"), "https://tastedev.net/api/announcements?product=tastemail&locale=ko");
        assert.equal(m.requestUrl("tasteetl", "zh_hant", "http://127.0.0.1:9/x?v=1"), "http://127.0.0.1:9/x?v=1&product=tasteetl&locale=zh-hant");
        assert.equal(m.requestUrl("taste&x=1", "ko", "https://h/a"), "https://h/a?product=tastex1&locale=ko");
        assert.equal(m.PRODUCTS.length, 7);
      },
    },
    {
      name: "닫은 공지는 최근 50개",
      run: () => {
        let seen: string[] = [];
        for (let i = 0; i < 60; i += 1) seen = m.rememberDismissed(seen, `id${i}`);
        assert.equal(seen.length, m.SEEN_MAX);
        assert.ok(!seen.includes("id9") && seen.includes("id10") && seen.includes("id59"));
        seen = m.rememberDismissed(seen, "id10");
        assert.equal(seen.at(-1), "id10");
        assert.equal(seen.length, 50);
        assert.deepEqual(m.rememberDismissed(["a"], "  "), ["a"]);
        assert.deepEqual(m.normalizeSeen(["a", "", 3, "b", "a"]), ["b", "a"]);
        assert.deepEqual(m.normalizeSeen("x"), []);
        // 저장소: 실패는 조용히.
        const box = new Map<string, string>();
        const storage = { getItem: (k: string) => box.get(k) ?? null, setItem: (k: string, v: string) => void box.set(k, v) };
        m.writeSeen(storage, "k", ["x", "y"]);
        assert.deepEqual(m.readSeen(storage, "k"), ["x", "y"]);
        assert.deepEqual(m.readSeen({ getItem: () => "{broken" }, "k"), []);
        assert.deepEqual(m.readSeen(null, "k"), []);
        m.writeSeen({ setItem: () => { throw new Error("꽉 참"); } }, "k", ["x"]);
      },
    },
    {
      name: "긴급이 먼저, 긴급은 닫을 수 없다",
      run: () => {
        const items = m.parseAnnouncements({
          announcements: [
            { id: "i", level: "info", title: "안내" },
            { id: "p", level: "update", title: "업데이트" },
            { id: "u", level: "urgent", title: "긴급" },
            { id: "i2", level: "info", title: "안내 둘" },
          ],
        });
        assert.deepEqual(m.visibleAnnouncements(items, ["i2", "u"]).map((x) => x.id), ["u", "p", "i"]);
        assert.equal(m.dismissible("urgent"), false);
        assert.equal(m.dismissible("update") && m.dismissible("info"), true);
      },
    },
    {
      name: "가져오기 실패는 조용히 빈 목록",
      run: async () => {
        const base = "https://example.invalid/api";
        const ok = await m.fetchAnnouncements({ product: "tastemail", lang: "ko", userAgent: "t/1", base, fetchImpl: fakeFetch({ ok: true, text: JSON.stringify(FIXTURE) }) });
        assert.equal(ok.length, 3);
        assert.deepEqual(await m.fetchAnnouncements({ product: "tastemail", lang: "ko", userAgent: "t/1", base, fetchImpl: fakeFetch({ ok: false, text: "{}" }) }), []);
        assert.deepEqual(await m.fetchAnnouncements({ product: "tastemail", lang: "ko", userAgent: "t/1", base, fetchImpl: fakeFetch({ ok: true, text: "<html>" }) }), []);
        assert.deepEqual(await m.fetchAnnouncements({ product: "tastemail", lang: "ko", userAgent: "t/1", base, fetchImpl: fakeFetch(new Error("망 없음")) }), []);
        // 보내는 것: 제품 · 언어 · User-Agent 뿐.
        let asked = "";
        let headers: Record<string, string> = {};
        await m.fetchAnnouncements({
          product: "tasteetl",
          lang: "ko",
          userAgent: "tasteetl-ide/0.1.0",
          base,
          fetchImpl: (async (url: string, init: RequestInit) => {
            asked = url;
            headers = init.headers as Record<string, string>;
            return { ok: true, text: async () => "{}" } as Response;
          }) as unknown as typeof fetch,
        });
        assert.equal(asked, `${base}?product=tasteetl&locale=ko`);
        assert.deepEqual(Object.keys(headers).sort(), ["Accept", "User-Agent"]);
      },
    },
    {
      name: "서버 캐시는 5분",
      run: async () => {
        const cache = m.announcementsCache();
        let loads = 0;
        const load = async () => {
          loads += 1;
          return m.parseAnnouncements(FIXTURE);
        };
        await cache.get("ko", load, 0);
        await cache.get("ko", load, m.CACHE_MS - 1);
        assert.equal(loads, 1);
        await cache.get("ko", load, m.CACHE_MS);
        assert.equal(loads, 2);
        await cache.get("en", load, m.CACHE_MS);
        assert.equal(loads, 3);
      },
    },
    {
      name: "띠: 긴급 먼저 · 닫기 없음 · 자세히 보기 링크 · 1/3",
      run: () => {
        const items = m.parseAnnouncements(FIXTURE);
        const html = renderToStaticMarkup(createElement(v.AnnouncementBar, { items }));
        assert.ok(html.includes('data-announcement-level="urgent"'));
        assert.ok(html.includes('aria-label="긴급 공지: 서버 점검 안내"'));
        assert.ok(!html.includes('aria-label="공지 닫기"'), "긴급은 닫기가 없다");
        assert.ok(html.includes('href="https://tastedev.net/support"') && html.includes('rel="noopener noreferrer"') && html.includes('target="_blank"'));
        assert.ok(html.includes("자세히 보기"));
        assert.ok(html.includes("1/3"));
        assert.ok(html.includes('aria-label="이전 공지"') && html.includes('aria-label="다음 공지"'));
        // 링크만 손가락 포인터(규격 2-7).
        assert.equal((html.match(/cursor:pointer/g) ?? []).length, 1);
      },
    },
    {
      name: "띠: 닫은 업데이트는 빠지고 안내에는 닫기가 있다, 없으면 그리지 않는다",
      run: () => {
        const items = m.parseAnnouncements(FIXTURE).filter((x) => x.level !== "urgent");
        const html = renderToStaticMarkup(createElement(v.AnnouncementBar, { items, initialSeen: ["p1"] }));
        assert.ok(html.includes('data-announcement-level="info"'));
        assert.ok(html.includes('aria-label="공지 닫기"'));
        assert.ok(!html.includes("1/"), "한 건이면 넘기기가 없다");
        assert.equal(renderToStaticMarkup(createElement(v.AnnouncementBar, { items, initialSeen: ["p1", "i1"] })), "");
        assert.equal(renderToStaticMarkup(createElement(v.AnnouncementBar, { items: [] })), "");
      },
    },
    {
      name: "띠: 긴 본문은 더 보기, 문구는 앱이 넘긴다",
      run: () => {
        const items = m.parseAnnouncements({ announcements: [{ id: "l", level: "update", title: "긴 공지", body: "하나\n둘\n셋" }] });
        const html = renderToStaticMarkup(createElement(v.AnnouncementBar, { items, texts: { ...m.KO_TEXTS, showMore: "More" } }));
        assert.ok(html.includes("More"));
        assert.ok(html.includes("white-space:pre-line"));
        assert.equal(m.likelyLong("짧음"), false);
      },
    },
    {
      name: "방식 · 이미지 읽기: 모르는 방식은 banner, 상대 이미지는 기준 호스트, 이미지가 없으면 imageOnly 아님",
      run: () => {
        const a = m.parseAnnouncements(
          {
            announcements: [
              { id: "t", level: "info", title: "토스트", style: "TOAST", imageUrl: "/api/announcements/t/image?v=0123456789ab", imageOnly: true },
              { id: "p", level: "info", title: "팝업", style: "popup", imageUrl: "https://cdn.tastedev.net/p.png" },
              { id: "b", level: "info", title: "아래", style: "bottom", imageUrl: "http://insecure/x.png", imageOnly: true },
              { id: "x", level: "info", title: "모름", style: "sidebar" },
              { id: "o", level: "info", title: "옛 응답" },
            ],
          },
          "https://tastedev.net/api/announcements",
        );
        assert.deepEqual(a.map((x) => x.style), ["toast", "popup", "bottom", "banner", "banner"]);
        assert.equal(a[0]?.imageUrl, "https://tastedev.net/api/announcements/t/image?v=0123456789ab");
        assert.equal(a[0]?.imageOnly, true);
        assert.equal(a[1]?.imageUrl, "https://cdn.tastedev.net/p.png");
        assert.equal(a[1]?.imageOnly, false);
        assert.equal(a[2]?.imageUrl, null, "http:// 이미지는 버린다");
        assert.equal(a[2]?.imageOnly, false, "이미지가 없으면 이미지만도 아니다");
        assert.equal(a[4]?.imageUrl, null);
        // 상대 주소 풀기(데스크톱 resolve_image_url 과 같음).
        assert.equal(m.resolveImageUrl("/api/a/image", "https://h:8443/x?y=1"), "https://h:8443/api/a/image");
        assert.equal(m.resolveImageUrl("/api/a/image", "http://127.0.0.1:9/x"), null, "기준이 https 가 아니면 상대 주소를 풀지 않는다");
        assert.equal(m.resolveImageUrl("//evil/x.png"), null);
        assert.equal(m.resolveImageUrl("img/x.png"), null);
        assert.equal(m.resolveImageUrl("https://a b/x.png"), null);
        assert.equal(m.resolveImageUrl(7), null);
        assert.equal(m.styleOf(undefined), "banner");
      },
    },
    {
      name: "방식별 고르기: 띠 · 토스트 3건, 팝업 · 아래 띠는 가장 최근 1건, 뺀 자리는 채우지 않는다",
      run: () => {
        const items = m.parseAnnouncements({
          announcements: [
            { id: "b-info", level: "info", title: "띠 안내" },
            { id: "b-urgent", level: "urgent", title: "띠 긴급" },
            { id: "b-update", level: "update", title: "띠 업데이트" },
            { id: "b-info2", level: "info", title: "띠 안내 둘", style: "banner" },
            { id: "t1", level: "info", title: "토스트", style: "toast" },
          ],
        });
        const more = m.parseAnnouncements({
          announcements: [
            { id: "p-old", level: "urgent", title: "옛 팝업", style: "popup", startsAt: "2026-09-01T00:00:00.000Z" },
            { id: "p-new", level: "info", title: "새 팝업", style: "popup", startsAt: "2026-09-20T00:00:00.000Z" },
            { id: "d-none", level: "info", title: "시작 없음", style: "bottom" },
            { id: "d-new", level: "info", title: "아래", style: "bottom", startsAt: "2026-09-02T00:00:00.000Z" },
          ],
        });
        const all = [...items, ...more];
        const r = m.routeAnnouncements(all, {}, "2026-10-02");
        assert.deepEqual(r.top.map((x) => x.id), ["b-urgent", "b-update", "b-info"], "긴급 → 업데이트 → 안내로 3건");
        assert.deepEqual(r.toasts.map((x) => x.id), ["t1"]);
        assert.equal(r.popup?.id, "p-new", "등급이 아니라 가장 최근에 시작한 것");
        assert.equal(r.bottom?.id, "d-new");
        // 닫은 것(긴급도 — 자세히 본 긴급) · 이번 실행에서 닫은 것 · 오늘 하루 보지 않기를 빼고, 빈자리를 채우지 않는다.
        const r2 = m.routeAnnouncements(all, { dismissed: ["b-urgent"], closed: ["d-new"], snoozed: ["2026-10-02 p-new"] }, "2026-10-02");
        assert.deepEqual(r2.top.map((x) => x.id), ["b-update", "b-info"], "b-info2 가 뒤이어 오지 않는다");
        assert.equal(r2.popup, null, "더 오래된 팝업이 대신 뜨지 않는다");
        assert.equal(r2.bottom, null);
        // 어제 오늘 하루 보지 않기는 오늘 소용없다.
        assert.equal(m.routeAnnouncements(all, { snoozed: ["2026-10-01 p-new"] }, "2026-10-02").popup?.id, "p-new");
        const empty = m.routeAnnouncements([]);
        assert.deepEqual(empty, { top: [], toasts: [], popup: null, bottom: null });
      },
    },
    {
      name: "누름 규칙: 긴급 ✕ 는 이번 실행만, 자세히 보기는 읽음 + 다시 안 띄움, 팝업은 오늘 하루",
      run: () => {
        const [info, urgent] = m.parseAnnouncements({
          announcements: [
            { id: "i", level: "info", title: "안내" },
            { id: "u", level: "urgent", title: "긴급" },
          ],
        });
        assert.ok(info && urgent);
        const today = "2026-10-02";
        const closeUrgent = m.applyNoticeAction(urgent, "top", "close", m.EMPTY_MEMORY, today);
        assert.deepEqual(closeUrgent.closed, ["u"]);
        assert.deepEqual(closeUrgent.dismissed, [], "긴급 ✕ 는 오래 기억하지 않는다");
        assert.equal(closeUrgent.changed, false);
        const closeInfo = m.applyNoticeAction(info, "toast", "close", m.EMPTY_MEMORY, today);
        assert.deepEqual(closeInfo.dismissed, ["i"]);
        assert.equal(closeInfo.changed, true);
        const popupClose = m.applyNoticeAction(info, "popup", "close", m.EMPTY_MEMORY, today);
        assert.deepEqual(popupClose.dismissed, [], "팝업 닫기는 이번 실행만");
        assert.deepEqual(popupClose.closed, ["i"]);
        const follow = m.applyNoticeAction(urgent, "bottom", "follow", m.EMPTY_MEMORY, today);
        assert.deepEqual(follow.read, ["u"]);
        assert.deepEqual(follow.dismissed, ["u"], "자세히 본 긴급도 다시 띄우지 않는다");
        const followPopup = m.applyNoticeAction(info, "popup", "follow", m.EMPTY_MEMORY, today);
        assert.deepEqual(followPopup.snoozed, ["2026-10-02 i"]);
        assert.deepEqual(followPopup.dismissed, []);
        const hide = m.applyNoticeAction(info, "popup", "hideToday", { ...m.EMPTY_MEMORY, snoozed: ["2026-10-01 old"] }, today);
        assert.deepEqual(hide.snoozed, ["2026-10-02 i"], "지난 날짜는 버린다");
        const expire = m.applyNoticeAction(info, "top", "expire", m.EMPTY_MEMORY, today);
        assert.deepEqual(expire.closed, ["i"]);
        assert.equal(expire.changed, false);
        // 오늘 하루 보지 않기 저장소: 오늘 것만 읽는다.
        const box = new Map<string, string>();
        const storage = { getItem: (k: string) => box.get(k) ?? null, setItem: (k: string, v: string) => void box.set(k, v) };
        m.writeSnoozed(storage, "s", ["2026-10-01 a", "2026-10-02 b", "2026-10-02 "]);
        assert.deepEqual(m.readSnoozed(storage, "s", today), ["2026-10-02 b"]);
        assert.deepEqual(m.readSnoozed({ getItem: () => "{" }, "s", today), []);
        assert.equal(m.isSnoozed(["2026-10-02 b"], "b", today), true);
        assert.equal(m.localDate(new Date(2026, 0, 5, 23, 59)), "2026-01-05");
        // 옛 띠 규칙에 이번 실행 목록: 긴급도 빠진다.
        assert.deepEqual(m.visibleAnnouncements([info, urgent], [], ["u"]).map((x) => x.id), ["i"]);
        assert.deepEqual(m.visibleAnnouncements([info, urgent], ["u", "i"]).map((x) => x.id), ["u"]);
      },
    },
    {
      name: "이미지 받기: png · jpeg · webp 만, 2MB 까지, 실패는 null",
      run: async () => {
        const png = new Uint8Array([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0, 0]);
        const jpeg = new Uint8Array([0xff, 0xd8, 0xff, 0xe0]);
        const webp = new Uint8Array([...Array.from("RIFF", (c) => c.charCodeAt(0)), 0, 0, 0, 0, ...Array.from("WEBP", (c) => c.charCodeAt(0))]);
        assert.equal(m.sniffImage(png), "image/png");
        assert.equal(m.sniffImage(jpeg), "image/jpeg");
        assert.equal(m.sniffImage(webp), "image/webp");
        assert.equal(m.sniffImage(new TextEncoder().encode("<svg/>")), null);
        assert.equal(m.sniffImage(new Uint8Array()), null);
        const serve = (bytes: Uint8Array, ok = true, length?: number) =>
          (async () => new Response(ok ? (bytes as BodyInit) : null, { status: ok ? 200 : 404, headers: length === undefined ? {} : { "content-length": String(length) } })) as unknown as typeof fetch;
        const url = "https://tastedev.net/api/announcements/a/image?v=1";
        const got = await m.fetchAnnouncementImage(url, { userAgent: "t/1", fetchImpl: serve(png) });
        assert.equal(got?.type, "image/png");
        assert.equal(got?.bytes.byteLength, png.byteLength);
        assert.equal(await m.fetchAnnouncementImage(url, { userAgent: "t/1", fetchImpl: serve(png, false) }), null);
        assert.equal(await m.fetchAnnouncementImage(url, { userAgent: "t/1", fetchImpl: serve(new TextEncoder().encode("<html>")) }), null);
        assert.equal(await m.fetchAnnouncementImage(url, { userAgent: "t/1", fetchImpl: serve(png, true, m.IMAGE_MAX_BYTES + 1) }), null, "알린 크기가 크면 받지 않는다");
        const big = new Uint8Array(m.IMAGE_MAX_BYTES + 1);
        big.set(png);
        assert.equal(await m.fetchAnnouncementImage(url, { userAgent: "t/1", fetchImpl: serve(big) }), null, "받다가 2MB 를 넘으면 버린다");
        assert.equal(await m.fetchAnnouncementImage("http://tastedev.net/x.png", { userAgent: "t/1", fetchImpl: serve(png) }), null);
        assert.equal(await m.fetchAnnouncementImage(url, { userAgent: "t/1", fetchImpl: fakeFetch(new Error("망 없음")) }), null);
      },
    },
    {
      name: "띠: session 을 넘기면 긴급에도 닫기, 넘기지 않으면 예전 그대로",
      run: () => {
        const items = m.parseAnnouncements(FIXTURE);
        const store = { getItem: () => null, setItem: () => undefined };
        const html = renderToStaticMarkup(createElement(v.AnnouncementBar, { items, session: { store, key: "k" } }));
        assert.ok(html.includes('data-announcement-level="urgent"'));
        assert.ok(html.includes('aria-label="공지 닫기"'), "긴급도 이번 실행에서 닫을 수 있다");
        const old = renderToStaticMarkup(createElement(v.AnnouncementBar, { items }));
        assert.ok(!old.includes('aria-label="공지 닫기"'));
        assert.ok(!old.includes("<img"), "imageSrc 가 없으면 그림을 그리지 않는다");
      },
    },
    {
      name: "띠: imageSrc 를 넘기면 작은 그림, imageOnly 면 그림만(제목은 대체 글, 링크는 그림 전체)",
      run: () => {
        const items = m.parseAnnouncements({
          announcements: [
            { id: "a", level: "update", title: "새 판 그림", body: "본문", url: "https://tastedev.net/a", imageUrl: "https://tastedev.net/a.png" },
          ],
        });
        const src = (one: { id: string }) => `/api/announcements/image?id=${one.id}`;
        const thumb = renderToStaticMarkup(createElement(v.AnnouncementBar, { items, imageSrc: src }));
        assert.ok(thumb.includes('src="/api/announcements/image?id=a"') && thumb.includes('alt=""') && thumb.includes('width="44"'));
        assert.ok(thumb.includes("새 판 그림") && thumb.includes("자세히 보기"));
        const only = m.parseAnnouncements({
          announcements: [{ id: "b", level: "info", title: "가을 행사", body: "본문", url: "https://tastedev.net/b", imageUrl: "https://tastedev.net/b.png", imageOnly: true }],
        });
        const html = renderToStaticMarkup(createElement(v.AnnouncementBar, { items: only, imageSrc: src }));
        assert.ok(html.includes('alt="가을 행사"'));
        assert.ok(!html.includes("<strong"), "제목 글을 그리지 않는다");
        assert.ok(!html.includes("자세히 보기"), "링크는 그림 전체");
        assert.ok(/<a [^>]*href="https:\/\/tastedev.net\/b"[^>]*><img /.test(html));
        // 앱이 null 을 주면 글만.
        const text = renderToStaticMarkup(createElement(v.AnnouncementBar, { items: only, imageSrc: () => null }));
        assert.ok(text.includes("가을 행사") && !text.includes("<img"));
      },
    },
    {
      name: "나눔: announcements.ts 는 React 없이 순수, announcements-view.ts 는 \"use client\" 로 시작",
      run: () => {
        // 시험 환경(jsdom)의 URL 과 섞이지 않게 경로 문자열로 읽는다.
        const here = dirname(fileURLToPath(import.meta.url));
        // 서버 모듈(route handler · *-server.ts)이 순수 파일만 끌어와도 Next(Turbopack) 빌드가 서도록 지킨다.
        const pure = readFileSync(join(here, "announcements.ts"), "utf8");
        const view = readFileSync(join(here, "announcements-view.ts"), "utf8");
        assert.doesNotMatch(pure, /from\s+["'](react|react-dom)(\/[^"']*)?["']/, "announcements.ts 는 react 를 끌어오지 않는다");
        assert.doesNotMatch(pure, /\buse(Effect|LayoutEffect|State|Memo|Ref|Callback)\s*\(/, "announcements.ts 에는 훅이 없다");
        assert.doesNotMatch(pure, /^\s*["']use client["']/m, "순수 파일에는 \"use client\" 가 없다");
        assert.ok(view.replace(/^\uFEFF/, "").startsWith('"use client";'), "announcements-view.ts 는 \"use client\" 로 시작한다");
        assert.match(view, /from "\.\/announcements\.ts"/, "화면 파일은 순수 파일을 끌어온다");
        assert.equal(typeof v.AnnouncementBar, "function");
        assert.equal("AnnouncementBar" in m, false, "순수 파일은 띠를 내보내지 않는다");
      },
    },
  ];
}
