import { k } from '@/lib/i18n/format';
// 서버 연결의 이름 · 꼴 — 브라우저 화면도 쓰므로 node 모듈을 가져오지 않는다(저장 · 암호화는 connections.ts).
//
// 용어(화면 문구): 「연결」 = 등록해 둔 항목(이름 · 주소 · 인증) — 고르고 · 더하고 · 고치고 · 지우는 것.
//                  「서버」 = 그 뒤의 실제 TASTEGEO · GeoServer — 켜짐 · 꺼짐 · 응답 · 데이터를 말할 때만.
// 예: 「연결 (2)」 「연결 관리」 「이 연결 쓰기」 / 「서버에 연결되지 않음」 「서버 응답」.

export const SERVER_KINDS = ['tastegeo', 'geoserver'] as const;
export type ServerKind = (typeof SERVER_KINDS)[number];
export const AUTH_MODES = ['none', 'basic', 'bearer'] as const;
export type AuthMode = (typeof AUTH_MODES)[number];
export const DEFAULT_SERVER_ID = 'default';

export const KIND_LABELS: Record<ServerKind, string> = { tastegeo: 'TASTEGEO', geoserver: 'GeoServer' };
export const AUTH_LABELS: Record<AuthMode, string> = { none: k('인증 없음'), basic: k('Basic(계정 · 비밀번호)'), bearer: k('Bearer 토큰') };
/** 주소 예시(종류별). GeoServer 는 보통 경로 앞부분 /geoserver 가 붙는다. */
export const URL_EXAMPLES: Record<ServerKind, string> = { tastegeo: 'http://127.0.0.1:8081', geoserver: 'http://127.0.0.1:8080/geoserver' };

/** 요청에 쓰는 연결(비밀 값이 풀린 꼴). 브라우저로는 보내지 않는다. */
export type ServerConnection = {
  id: string;
  name: string;
  kind: ServerKind;
  baseUrl: string;
  authMode: AuthMode;
  username: string;
  secret: string;
  timeoutMs: number;
  builtin: boolean;
  /** 기본 서버를 화면에서 수정해 admin.env 값 대신 쓰는 중인지(연결 파일의 defaultOverride). */
  overridden?: boolean;
  /** Opaque execution target version and full configuration CAS revision. */
  targetVersion?: string;
  revision?: string;
  generation?: string;
};

/** 브라우저로 보내는 꼴 — 비밀 값 대신 있는지만. */
export type ServerConnectionView = Omit<ServerConnection, 'secret'> & { hasSecret: boolean };
