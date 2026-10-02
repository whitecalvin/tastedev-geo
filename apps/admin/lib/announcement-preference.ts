// "앱 안 공지 받기"(규격 2-13 설정, 기본 켬) — 셸 상태 줄의 "공지" 단추(좁은 화면은 전체 메뉴). 다른 사용자 설정(외부 이미지 · 오류 보고)처럼
// 이 브라우저의 localStorage 에 둔다. 끄면 화면이 /api/announcements 를 부르지 않고(앱 서버도 tastedev.net 에 묻지 않음)
// 띠 · 종 · 토스트 · 팝업 · 아래 띠를 모두 숨긴다. 다시 켜면 곧바로 한 번 받는다.

export const ANNOUNCEMENT_PREFERENCE_KEY = "tastegeo:announcements:v1:enabled";
export const announcementPreferenceEvent = "tastegeo:announcement-preference";

/** 받기가 켜져 있는지. 값이 없거나 읽을 수 없으면 켬(기본). */
export function announcementsWanted(): boolean {
  try {
    return window.localStorage.getItem(ANNOUNCEMENT_PREFERENCE_KEY) !== "off";
  } catch {
    return true;
  }
}

/** 설정을 적고 알린다. 저장에 실패하면 던진다(설정 화면이 알림을 보인다). */
export function setAnnouncementsWanted(wanted: boolean): void {
  window.localStorage.setItem(ANNOUNCEMENT_PREFERENCE_KEY, wanted ? "on" : "off");
  window.dispatchEvent(new Event(announcementPreferenceEvent));
}

/** 바뀜을 듣는다(이 탭 · 다른 탭). */
export function subscribeAnnouncementPreference(onChange: () => void): () => void {
  const onStorage = (event: StorageEvent) => {
    if (event.key === null || event.key === ANNOUNCEMENT_PREFERENCE_KEY) onChange();
  };
  window.addEventListener("storage", onStorage);
  window.addEventListener(announcementPreferenceEvent, onChange);
  return () => {
    window.removeEventListener("storage", onStorage);
    window.removeEventListener(announcementPreferenceEvent, onChange);
  };
}
