"use client";

// 공지사항 종과 목록(규격 2-13 "공지사항 창 · 종") — 셸 맨 위 줄(좁은 화면은 위 막대)에 둔다.
// 종: 안 읽은 공지(읽지 않았고 띠에서 닫지도 않은 것)가 있으면 점(긴급이 있으면 danger, 아니면 accent).
// 목록: 받은 공지 전부(닫은 것 포함), 긴급 → 업데이트 → 안내. 열면 모두 읽음. 닫은 공지는 "닫음" 알약과
// "다시 띠에 보이기". 한 번도 받지 못했으면 "공지를 받아 오지 못했습니다" + "다시 받기".
// 공지가 꺼져 있으면(피드 없음 · TASTEGEO_ANNOUNCEMENTS=0 · 상태 줄 "공지" 끔) 종도 없다.
// 공지에 그림이 있으면 카드에도 그림(높이 ≤ 160, "이미지만" 이면 제목 대신 그림 — 제목은 대체 글).

import { Bell, CircleAlert, Info, Megaphone, X } from "lucide-react";
import { useEffect, useMemo, useRef, useState } from "react";

import {
  markAnnouncementsRead,
  openedMoreInfo,
  refreshAnnouncements,
  reshowAnnouncement,
  useAnnouncements,
} from "@/components/announcements/announcement-store";
import { announcementImageSrc, isDismissed, listOrder, periodText, unreadAnnouncements } from "@/lib/announcement-memory";
import { dismissible, type Level } from "@/lib/tastedev-announcements/announcements";
import { useT } from '@/lib/i18n/client';
import { k } from '@/lib/i18n/format';

const LEVEL_NAME: Record<Level, string> = { urgent: k('긴급'), update: k('업데이트'), info: k('안내') };

function LevelIcon({ level }: { level: Level }) {
  if (level === "urgent") return <CircleAlert aria-hidden="true" size={16} />;
  if (level === "update") return <Megaphone aria-hidden="true" size={16} />;
  return <Info aria-hidden="true" size={16} />;
}

export function AnnouncementBell({ className = "" }: { className?: string }) {
  const t = useT();
  const { enabled, status, loaded, items, seen, read } = useAnnouncements();
  const [open, setOpen] = useState(false);
  const [brokenImages, setBrokenImages] = useState<string[]>([]);
  const areaRef = useRef<HTMLDivElement>(null);
  const triggerRef = useRef<HTMLButtonElement>(null);
  const unread = useMemo(() => unreadAnnouncements(items, seen, read), [items, seen, read]);
  const ordered = useMemo(() => listOrder(items), [items]);
  const urgentUnread = unread.some((one) => one.level === "urgent");

  // 열려 있는 동안 받은 공지도 읽음으로.
  useEffect(() => {
    if (open) markAnnouncementsRead();
  }, [open, items]);

  useEffect(() => {
    if (!open) return;
    const closeOutside = (event: PointerEvent) => {
      if (event.target instanceof Node && !areaRef.current?.contains(event.target)) setOpen(false);
    };
    const closeOnEscape = (event: KeyboardEvent) => {
      if (event.key !== "Escape") return;
      setOpen(false);
      triggerRef.current?.focus();
    };
    document.addEventListener("pointerdown", closeOutside);
    document.addEventListener("keydown", closeOnEscape);
    return () => {
      document.removeEventListener("pointerdown", closeOutside);
      document.removeEventListener("keydown", closeOnEscape);
    };
  }, [open]);

  if (!enabled) return null;
  // 공지 모듈의 bellLabel 은 한국어 원문 — 화면 언어로 같은 꼴을 만든다.
  const label = unread.length ? t('공지사항 (안 읽음 {0}건)', unread.length) : t('공지사항');

  return (
    <div className={`tg-announcement-bell${className ? ` ${className}` : ""}`} ref={areaRef}>
      <button
        ref={triggerRef}
        className="tg-announcement-bell-trigger"
        type="button"
        aria-label={label}
        title={label}
        aria-haspopup="dialog"
        aria-expanded={open}
        aria-controls="tg-announcement-list"
        onClick={() => setOpen((was) => !was)}
      >
        <Bell aria-hidden="true" size={19} />
        {unread.length > 0 && <span className={`tg-announcement-dot${urgentUnread ? " urgent" : ""}`} aria-hidden="true" />}
      </button>
      {open && (
        <section className="tg-announcement-list" id="tg-announcement-list" role="dialog" aria-label={t('공지사항')}>
          <header>
            <Bell aria-hidden="true" size={16} />
            <strong>{t('공지사항')}</strong>
            <button type="button" aria-label={t('공지사항 닫기')} onClick={() => { setOpen(false); triggerRef.current?.focus(); }}>
              <X aria-hidden="true" size={16} />
            </button>
          </header>
          <div className="tg-announcement-list-body">
            {ordered.length > 0 ? (
              <ol>
                {ordered.map((item) => {
                  const closed = isDismissed(item, seen);
                  const period = periodText(item.startsAt, item.endsAt);
                  const src = brokenImages.includes(item.id) ? null : announcementImageSrc(item);
                  const onlyImage = src !== null && item.imageOnly;
                  return (
                    <li key={item.id} data-level={item.level}>
                      <p className="tg-announcement-level">
                        <LevelIcon level={item.level} />
                        <span>{t(LEVEL_NAME[item.level])}</span>
                        {closed && <em>{t('닫음')}</em>}
                      </p>
                      {src && (
                        // 앱 서버가 대신 받은 공지 그림(크기를 모르는 동적 응답) — next/image 최적화 대상이 아니다.
                        // eslint-disable-next-line @next/next/no-img-element
                        <img className="tg-announcement-image" src={src} alt={onlyImage ? item.title : ""} onError={() => setBrokenImages((before) => [...before, item.id])} />
                      )}
                      <h3 className={onlyImage ? "sr-only" : undefined}>{item.title}</h3>
                      {period && <p className="tg-announcement-period">{t('기간&nbsp;&nbsp;')}{period}</p>}
                      {item.body && <p className="tg-announcement-body">{item.body}</p>}
                      {(item.url || (closed && dismissible(item.level))) && (
                        <div className="tg-announcement-actions">
                          {item.url && (
                            <a href={item.url} target="_blank" rel="noopener noreferrer" onClick={() => openedMoreInfo(item)}>
                              {t('자세히 보기')}</a>
                          )}
                          {closed && dismissible(item.level) && (
                            <button type="button" onClick={() => reshowAnnouncement(item.id)}>{t('다시 띠에 보이기')}</button>
                          )}
                        </div>
                      )}
                    </li>
                  );
                })}
              </ol>
            ) : !loaded && status === "failed" ? (
              <div className="tg-announcement-empty">
                <p>{t('공지를 받아 오지 못했습니다')}</p>
                <button type="button" onClick={() => void refreshAnnouncements()}>{t('다시 받기')}</button>
              </div>
            ) : !loaded ? (
              <p className="tg-announcement-empty" role="status">{t('공지를 받아 오는 중…')}</p>
            ) : (
              <p className="tg-announcement-empty">{t('게시 중인 공지가 없습니다')}</p>
            )}
          </div>
        </section>
      )}
    </div>
  );
}
