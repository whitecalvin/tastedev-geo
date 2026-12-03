// 카탈로그 이름 규칙 — 한글을 비롯한 모든 문자의 글자와 숫자, _ . - (서버 tastegeo-catalog 의 valid_catalog_name 과 같은 글자). node 모듈 없음.

/** 워크스페이스 · 저장소 · 레이어 · 스타일 이름. 첫 글자는 글자나 _. */
export const CATALOG_NAME = /^[\p{L}_][\p{L}\p{N}_.-]{0,159}$/u;
/** 워크스페이스:레이어. */
export const LAYER_NAME = /^[\p{L}_][\p{L}\p{N}_.-]{0,159}:[\p{L}_][\p{L}\p{N}_.-]{0,159}$/u;
/** DB 식별자(테이블 · 컬럼 · 매개변수). */
export const IDENTIFIER = /^[\p{L}_][\p{L}\p{N}_]{0,62}$/u;

/** 이름에 쓸 수 없는 글자를 _ 로 바꾼다. 맥 파일 이름의 풀어쓴 한글은 모아쓴다. */
export function nameText(value: string): string {
  return value.normalize('NFC').replace(/[^\p{L}\p{N}_.-]+/gu, '_');
}

/** 내려받기 파일 이름 헤더. 헤더에는 ASCII 만 쓸 수 있어 RFC 5987 로 적는다. */
export function attachmentHeader(fileName: string): string {
  return `attachment; filename*=UTF-8''${encodeURIComponent(fileName)}`;
}
