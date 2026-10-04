"use client";

// 겹쳐 뜨는 앱 안 공지(규격 2-13 홈페이지 방식 대응) — 로그인한 화면의 루트 레이아웃에 하나만 둔다(모든 화면 같음).
// - 토스트(style=toast): 오른쪽 위(머리글 아래), 폭 360, 최대 3건 쌓임, ✕ 는 안내 · 업데이트를 기억하고 긴급은 이번 실행만.
// - 팝업(style=popup): 가운데 창 하나(가장 최근 시작), "오늘 하루 보지 않기" · "닫기"(이번 실행만) · Esc.
// - 아래 띠(style=bottom): 화면 아래 가운데(가장 최근 시작 1건), 폭 min(960, 화면 − 32).
// 고르기 · 누름 규칙은 공통 모듈(`routeAnnouncements` · `applyNoticeAction`)이 정한다. 그림은 앱 서버가 대신 받은 주소,
// "이미지만" 이면 글 대신 그림만(제목은 대체 글, 링크는 그림 전체). 그림을 못 불러오면 글만.

import { ArrowUpRight, CircleAlert, Info, Megaphone, X } from "lucide-react";
import { useEffect, useMemo, useRef, useState, type ReactNode } from "react";

import { noticeAction, useAnnouncements } from "@/components/announcements/announcement-store";
import { announcementImageSrc } from "@/lib/announcement-memory";
import { routeAnnouncements, type Announcement, type Level, type NoticePlace } from "@/lib/tastedev-announcements/announcements";
import { useT } from '@/lib/i18n/client';
import { k } from '@/lib/i18n/format';

const LEVEL_NAME: Record<Level, string> = { urgent: k('긴급'), update: k('업데이트'), info: k('안내') };

function LevelIcon({ level, size = 13 }: { level: Level; size?: number }) {
  if (level === "urgent") return <CircleAlert aria-hidden="true" size={size} />;
  if (level === "update") return <Megaphone aria-hidden="true" size={size} />;
  return <Info aria-hidden="true" size={size} />;
}

function Badge({ level }: { level: Level }) {
  const t = useT();
  return <span className="tg-notice-badge"><LevelIcon level={level} /><span>{t(LEVEL_NAME[level])}</span></span>;
}

function useBrokenImages() {
  const [broken, setBroken] = useState<string[]>([]);
  const srcOf = (item: Announcement) => (broken.includes(item.id) ? null : announcementImageSrc(item));
  const fail = (id: string) => setBroken((before) => (before.includes(id) ? before : [...before, id]));
  return { srcOf, fail };
}

type CardProps = { item: Announcement; place: NoticePlace; src: string | null; onImageError: () => void };

/** 그림(이미지만이면 링크 전체). */
function Picture({ item, place, src, onImageError, onlyImage }: CardProps & { onlyImage: boolean }) {
  if (!src) return null;
  // 앱 서버가 대신 받은 공지 그림(크기를 모르는 동적 응답) — next/image 최적화 대상이 아니다.
  // eslint-disable-next-line @next/next/no-img-element
  const image = <img className="tg-notice-image" src={src} alt={onlyImage ? item.title : ""} onError={onImageError} />;
  if (onlyImage && item.url) {
    return <a className="tg-notice-image-link" href={item.url} target="_blank" rel="noopener noreferrer" onClick={() => noticeAction(item, place, "follow")}>{image}</a>;
  }
  return image;
}

function MoreInfo({ item, place, className }: { item: Announcement; place: NoticePlace; className: string }) {
  const t = useT();
  if (!item.url) return null;
  return (
    <a className={className} href={item.url} target="_blank" rel="noopener noreferrer" onClick={() => noticeAction(item, place, "follow")}>
      {t('자세히 보기')}<ArrowUpRight aria-hidden="true" size={14} />
    </a>
  );
}

function CloseButton({ item, place }: { item: Announcement; place: NoticePlace }) {
  const t = useT();
  return (
    <button className="tg-notice-close" type="button" aria-label={t('공지 닫기')} title={t('공지 닫기')} onClick={() => noticeAction(item, place, "close")}>
      <X aria-hidden="true" size={16} />
    </button>
  );
}

function Toast(props: CardProps) {
  const t = useT();
  const { item, src } = props;
  const onlyImage = src !== null && item.imageOnly;
  return (
    <section className={`tg-notice-toast${onlyImage ? " image-only" : ""}`} role="status" aria-label={`${t(LEVEL_NAME[item.level])}: ${item.title}`} data-level={item.level}>
      <Picture {...props} onlyImage={onlyImage} />
      {onlyImage ? <CloseButton item={item} place="toast" /> : (
        <div className="tg-notice-toast-body">
          <header><Badge level={item.level} /><CloseButton item={item} place="toast" /></header>
          <strong>{item.title}</strong>
          {item.body && <p>{item.body}</p>}
          <MoreInfo item={item} place="toast" className="tg-notice-link" />
        </div>
      )}
    </section>
  );
}

function Popup(props: CardProps) {
  const t = useT();
  const { item, src } = props;
  const onlyImage = src !== null && item.imageOnly;
  const dialogRef = useRef<HTMLElement>(null);
  useEffect(() => {
    const before = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    dialogRef.current?.focus();
    return () => before?.focus();
  }, [item.id]);
  return (
    <div className="tg-notice-popup-backdrop" role="presentation">
      <section
        ref={dialogRef}
        className="tg-notice-popup"
        role="dialog"
        aria-modal="true"
        aria-labelledby="tg-notice-popup-title"
        data-level={item.level}
        tabIndex={-1}
        onKeyDown={(event) => {
          if (event.key !== "Escape") return;
          event.preventDefault();
          event.stopPropagation();
          noticeAction(item, "popup", "close");
        }}
      >
        <header>
          <LevelIcon level={item.level} size={16} />
          <strong>{t('공지사항')}</strong>
          <CloseButton item={item} place="popup" />
        </header>
        <div className="tg-notice-popup-body">
          <Picture {...props} onlyImage={onlyImage} />
          {onlyImage ? <h2 id="tg-notice-popup-title" className="sr-only">{item.title}</h2> : (
            <>
              <Badge level={item.level} />
              <h2 id="tg-notice-popup-title">{item.title}</h2>
              {item.body && <p>{item.body}</p>}
              <MoreInfo item={item} place="popup" className="tg-notice-popup-more" />
            </>
          )}
        </div>
        <footer>
          <button type="button" className="tg-notice-ghost" onClick={() => noticeAction(item, "popup", "hideToday")}>{t('오늘 하루 보지 않기')}</button>
          <button type="button" className="tg-notice-secondary" onClick={() => noticeAction(item, "popup", "close")}>{t('닫기')}</button>
        </footer>
      </section>
    </div>
  );
}

function Bottom(props: CardProps) {
  const t = useT();
  const { item, src } = props;
  const onlyImage = src !== null && item.imageOnly;
  return (
    <section className={`tg-notice-bottom${onlyImage ? " image-only" : ""}`} role="status" aria-label={`${t(LEVEL_NAME[item.level])}: ${item.title}`} data-level={item.level}>
      {onlyImage ? <Picture {...props} onlyImage /> : (
        <>
          <Badge level={item.level} />
          <div className="tg-notice-bottom-text">
            <strong>{item.title}</strong>
            {item.body && <p>{item.body}</p>}
          </div>
          <MoreInfo item={item} place="bottom" className="tg-notice-bottom-more" />
        </>
      )}
      <CloseButton item={item} place="bottom" />
    </section>
  );
}

export function AnnouncementOverlays() {
  const t = useT();
  const { enabled, items, seen, closed, snoozed } = useAnnouncements();
  const routed = useMemo(() => routeAnnouncements(items, { dismissed: seen, closed, snoozed }), [items, seen, closed, snoozed]);
  const { srcOf, fail } = useBrokenImages();
  if (!enabled) return null;
  const card = (item: Announcement, place: NoticePlace): CardProps => ({ item, place, src: srcOf(item), onImageError: () => fail(item.id) });
  const layers: ReactNode[] = [];
  if (routed.toasts.length > 0) {
    layers.push(
      <div key="toasts" className="tg-notice-toasts" aria-label={t('공지 알림')}>
        {routed.toasts.map((item) => <Toast key={item.id} {...card(item, "toast")} />)}
      </div>,
    );
  }
  if (routed.bottom) layers.push(<Bottom key="bottom" {...card(routed.bottom, "bottom")} />);
  if (routed.popup) layers.push(<Popup key="popup" {...card(routed.popup, "popup")} />);
  if (layers.length === 0) return null;
  return <div className="tg-notice-layer">{layers}</div>;
}
