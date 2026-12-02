import { k, kf } from '@/lib/i18n/format';
// GeoServer 전환 점검 — GeoServer 에서 TASTEGEO 로 옮길 때 무엇이 그대로 오고, 무엇이 손봐야 하고, 무엇이 안 오는지(components/migration-report.tsx).
//   1) GeoServer 연결 점검: REST 로 저장소 · 스타일 · 레이어 그룹의 종류를 읽어 TASTEGEO 가져오기 규칙(tastegeo-catalog)으로 가른다.
//   2) data_dir 점검: TASTEGEO 서버가 자기 가져오기를 실제로 돌려 낸 보고(/admin/migration/report)를 읽기 쉽게 푼다.
// 브라우저에서도 쓰므로 node 모듈을 가져오지 않는다.

export type Verdict = 'supported' | 'partial' | 'unsupported';
export type MigrationItemKind = 'datastore' | 'coveragestore' | 'wmsstore' | 'layergroup' | 'style';

export type MigrationItem = { kind: MigrationItemKind; name: string; type: string; verdict: Verdict; reason: string };

export type RestMigrationReport = {
  server: { id: string; name: string };
  counts: { workspaces: number; layers: number };
  items: MigrationItem[];
  /** 너무 많아 자세히 보지 않은 스타일 수. */
  unchecked: number;
  errors: string[];
};

export const VERDICT_LABEL: Record<Verdict, string> = { supported: k('그대로'), partial: k('손봐야'), unsupported: k('안 옮겨짐') };
export const KIND_LABEL: Record<MigrationItemKind, string> = {
  datastore: k('데이터 저장소'), coveragestore: k('커버리지 저장소'), wmsstore: k('WMS 저장소'), layergroup: k('레이어 그룹'), style: k('스타일'),
};

/** GeoServer REST 의 connectionParameters.entry 에서 열쇠 하나. */
export function connectionParameter(store: unknown, key: string): string | null {
  const entries = (store as { connectionParameters?: { entry?: unknown } } | null)?.connectionParameters?.entry;
  const list = Array.isArray(entries) ? entries : entries ? [entries] : [];
  for (const one of list) {
    const item = one as { '@key'?: unknown; $?: unknown };
    if (item['@key'] === key && typeof item.$ === 'string') return item.$;
  }
  return null;
}

/** 파일 주소가 data_dir 안(file:상대 경로)인가. 절대 경로 · 다른 드라이브면 false. */
export function insideDataDir(url: string | null): boolean {
  if (!url) return false;
  const path = url.replace(/^file:/i, '');
  return !/^(\/|\\|[A-Za-z]:)/.test(path) && !path.split(/[\\/]/).includes('..');
}

/** 데이터 저장소 — PostGIS · Shapefile · GeoPackage 만 가져온다(tastegeo-catalog import_stores). */
export function classifyDataStore(name: string, store: unknown): MigrationItem {
  const record = (store as { dataStore?: Record<string, unknown> } | null)?.dataStore ?? {};
  const url = connectionParameter(record, 'url') ?? connectionParameter(record, 'database');
  // REST 문서에 type 이 빠진 파일 저장소(GeoServer 데모의 shapefile 등)는 파일 확장자로 짐작한다.
  const guessed = !url ? null : /\.gpkg$/i.test(url) ? 'GeoPackage' : /\.shp$/i.test(url) || !/\.[a-z0-9]{2,5}$/i.test(url) ? 'Shapefile' : null;
  const type = typeof record.type === 'string' ? record.type : connectionParameter(record, 'dbtype') ?? guessed ?? k('알 수 없음');
  const kind = `${type} ${connectionParameter(record, 'dbtype') ?? ''}`.toLowerCase();
  if (kind.includes('postgis')) {
    const jndi = kind.includes('jndi');
    return {
      kind: 'datastore', name, type, verdict: 'partial',
      reason: jndi
        ? k('JNDI 연결은 옮겨지지 않습니다. TASTEGEO 는 PostGIS 를 비밀 값 POSTGIS_URL(접속 문자열)로 엽니다 — 서버 환경에 넣으세요.')
        : k('PostGIS 는 옮겨지지만 접속 정보는 오지 않습니다. 서버 환경에 POSTGIS_URL 을 넣으세요(여러 DB 면 저장소마다 비밀 이름을 따로 지정).'),
    };
  }
  if (kind.includes('shape') || kind.includes('geopackage') || kind.includes('geopkg')) {
    return insideDataDir(url)
      ? { kind: 'datastore', name, type, verdict: 'supported', reason: k('data_dir 안의 파일 — 그대로 옮겨집니다.') }
      : { kind: 'datastore', name, type, verdict: 'partial', reason: kf('파일이 data_dir 밖에 있습니다({0}). data_dir 안으로 옮기고 file:상대 경로로 바꾸세요.', url ?? k('경로 없음')) };
  }
  return { kind: 'datastore', name, type, verdict: 'unsupported', reason: k('이 종류의 저장소는 가져오지 않습니다. 데이터를 PostGIS · GeoPackage · Shapefile 로 옮기세요.') };
}

/** 커버리지 저장소 — GeoTIFF · COG · ImageMosaic · ArcGrid · WorldImage(PNG · TIFF) 만. */
export function classifyCoverageStore(name: string, store: unknown): MigrationItem {
  const record = (store as { coverageStore?: Record<string, unknown> } | null)?.coverageStore ?? {};
  const type = typeof record.type === 'string' ? record.type : k('알 수 없음');
  const lower = type.toLowerCase();
  if (lower.includes('worldimage') && typeof record.url === 'string' && !/\.(png|tiff?)$/i.test(record.url)) {
    return { kind: 'coveragestore', name, type, verdict: 'unsupported', reason: k('WorldImage 는 PNG · TIFF 만 읽습니다 — JPEG 는 GeoTIFF 나 PNG 로 바꾸세요.') };
  }
  if (lower.includes('geotiff') || lower.includes('cog') || lower.includes('imagemosaic') || lower.includes('arcgrid') || lower.includes('worldimage')) {
    const url = typeof record.url === 'string' ? record.url : null;
    return insideDataDir(url)
      ? { kind: 'coveragestore', name, type, verdict: lower.includes('imagemosaic') ? 'partial' : 'supported', reason: lower.includes('imagemosaic') ? k('ImageMosaic 는 GeoTIFF 조각과 파일 이름의 시간 · 높이(indexer.properties)를 읽습니다 — 색인 DB(datastore.properties)로만 시간을 두었다면 확인하세요.') : k('data_dir 안의 파일 — 그대로 옮겨집니다.') }
      : { kind: 'coveragestore', name, type, verdict: 'partial', reason: kf('파일이 data_dir 밖에 있습니다({0}). data_dir 안으로 옮기세요.', url ?? k('경로 없음')) };
  }
  return { kind: 'coveragestore', name, type, verdict: 'unsupported', reason: k('이 래스터 형식은 가져오지 않습니다. GeoTIFF(COG 권장)로 바꾸세요.') };
}

export function classifyWmsStore(name: string): MigrationItem {
  return { kind: 'wmsstore', name, type: 'WMS', verdict: 'partial', reason: k('data_dir 에서는 오지 않습니다. 옮긴 뒤 TASTEGEO REST(외부 WMS 저장소)로 다시 만드세요.') };
}

/** 레이어 그룹 — NAMED · SINGLE 만. */
export function classifyLayerGroup(name: string, group: unknown): MigrationItem {
  const mode = String((group as { layerGroup?: { mode?: unknown } } | null)?.layerGroup?.mode ?? 'SINGLE').toUpperCase();
  return mode === 'NAMED' || mode === 'SINGLE'
    ? { kind: 'layergroup', name, type: mode, verdict: 'supported', reason: k('그대로 옮겨집니다.') }
    : { kind: 'layergroup', name, type: mode, verdict: 'unsupported', reason: kf('{0} 모드는 가져오지 않습니다. NAMED 나 SINGLE 로 바꾸세요.', mode) };
}

/** 스타일 — SLD 는 그대로, GeoServer CSS · YSLD · MBStyle 은 SLD 로 바꿔 받는다. */
export function classifyStyle(name: string, style: unknown): MigrationItem {
  const format = String((style as { style?: { format?: unknown } } | null)?.style?.format ?? 'sld').toLowerCase();
  if (format === 'sld') return { kind: 'style', name, type: 'SLD', verdict: 'supported', reason: k('그대로 옮겨집니다(styles 폴더의 .sld).') };
  if (format === 'css' || format === 'ysld' || format === 'mbstyle') {
    return { kind: 'style', name, type: format.toUpperCase(), verdict: 'partial', reason: k('SLD 로 바꿔 받습니다. z-index · 렌더링 변환은 빠지니 지도 미리보기로 확인하세요.') };
  }
  return { kind: 'style', name, type: format.toUpperCase(), verdict: 'unsupported', reason: kf('{0} 스타일은 그리지 않습니다. GeoServer 에서 SLD 로 내보내 바꾸세요.', format.toUpperCase()) };
}

/** REST 목록 문서({"dataStores":{"dataStore":[{name}]}} 꼴, 비면 "")의 이름들. */
export function namesOf(value: unknown, outer: string, inner: string): string[] {
  const holder = (value as Record<string, unknown> | null)?.[outer];
  const list = holder && typeof holder === 'object' ? (holder as Record<string, unknown>)[inner] : null;
  const items = Array.isArray(list) ? list : list ? [list] : [];
  return items.map((one) => (one as { name?: unknown })?.name).filter((one): one is string => typeof one === 'string');
}

export function verdictCounts(items: MigrationItem[]): Record<Verdict, number> {
  const counts: Record<Verdict, number> = { supported: 0, partial: 0, unsupported: 0 };
  for (const item of items) counts[item.verdict] += 1;
  return counts;
}

/** data_dir 점검의 문제 코드(tastegeo-catalog 가져오기)를 사람 말로. */
export const ISSUE_TEXT: Record<string, string> = {
  'unsupported-datastore-type': k('가져오지 않는 데이터 저장소 종류(PostGIS · Shapefile · GeoPackage 만)'),
  'unsupported-coverage-store-type': k('가져오지 않는 래스터 형식(GeoTIFF · COG · ImageMosaic · ArcGrid · WorldImage 만)'),
  'unsupported-layer-group-mode': k('NAMED · SINGLE 이 아닌 레이어 그룹'),
  'unsupported-namespace-mapping': k('워크스페이스와 이름이 다른 네임스페이스'),
  'unsafe-or-unavailable-datastore-url': k('저장소 파일이 data_dir 밖이거나 없음 — data_dir 안으로 옮기세요'),
  'unsafe-or-unavailable-coverage-store-url': k('래스터 파일이 data_dir 밖이거나 없음 — data_dir 안으로 옮기세요'),
  'coverage-store-url-missing': k('래스터 저장소에 파일 경로가 없음'),
  'store-workspace-not-imported': k('워크스페이스를 못 가져와 그 저장소도 빠짐'),
  'coverage-store-workspace-not-imported': k('워크스페이스를 못 가져와 그 래스터 저장소도 빠짐'),
  'feature-type-store-not-imported': k('저장소를 못 가져와 그 피처 타입도 빠짐'),
  'coverage-store-not-imported': k('래스터 저장소를 못 가져와 그 커버리지도 빠짐'),
  'layer-group-layer-not-imported': k('레이어 그룹의 레이어가 빠져 그룹도 빠짐'),
  'layer-group-style-not-imported': k('레이어 그룹의 스타일이 빠짐'),
  'duplicate-layer-group-name': k('같은 이름의 레이어 그룹'),
  'duplicate-style-source': k('같은 SLD 를 둘 이상의 스타일이 씀'),
  'sld-outside-supported-style-directory': k('styles 폴더 밖의 SLD'),
  'style-metadata-source-unavailable': k('스타일 설정이 가리키는 SLD 파일이 없음'),
  'style-metadata-id-or-name-missing': k('스타일 설정에 id · 이름이 없음'),
  'invalid-style-metadata': k('읽을 수 없는 스타일 설정'),
  'style-converted-with-warnings': k('CSS · YSLD 스타일을 SLD 로 바꾸며 일부(z-index · 렌더링 변환 등)를 뺌'),
  'style-conversion-failed': k('CSS · YSLD 스타일을 SLD 로 바꾸지 못함'),
  'missing-style-source': k('스타일 설정이 가리키는 파일이 없음'),
  'invalid-style-name': k('쓸 수 없는 스타일 이름'),
  'invalid-workspace-name': k('쓸 수 없는 워크스페이스 이름'),
  'namespace-prefix-missing': k('네임스페이스 접두어 없음'),
  'namespace-uri-missing': k('네임스페이스 URI 없음'),
  'invalid-store-name': k('쓸 수 없는 저장소 이름'),
  'invalid-coverage-store-name': k('쓸 수 없는 래스터 저장소 이름'),
  'invalid-feature-type-name': k('쓸 수 없는 피처 타입 이름'),
  'invalid-feature-type-store-name': k('피처 타입이 가리키는 저장소 이름이 이상함'),
  'invalid-coverage-name': k('쓸 수 없는 커버리지 이름'),
  'invalid-native-coverage-name': k('원본 커버리지 이름이 이상함'),
  'invalid-native-feature-type-name': k('원본 테이블 이름이 이상함'),
  'invalid-native-store-schema': k('PostGIS 스키마 이름이 이상함'),
  'invalid-layer-group-members': k('레이어 그룹 구성원이 이상함'),
  'invalid-layer-group-name': k('쓸 수 없는 레이어 그룹 이름'),
  'service-title-missing-or-invalid': k('서비스 제목이 없거나 이상함(기본값을 씀)'),
};

export const FILE_CLASS_LABEL: Record<string, string> = { supported: k('읽음'), partial: k('일부 · 보존'), unsupported: k('안 읽음'), corrupt: k('깨짐 · 링크') };

export function issueText(code: string): string {
  return ISSUE_TEXT[code] ?? code;
}
