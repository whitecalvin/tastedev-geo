import { k } from '@/lib/i18n/format';
import type { PlanCategory } from './import';

/** 설정 묶음 항목 종류의 화면 이름(열쇠 = 한국어 원문, 화면에서 t()). */
export const CATEGORY_LABEL: Record<PlanCategory, string> = {
  workspace: k('워크스페이스'), style: k('스타일'), datastore: k('데이터스토어'), coveragestore: k('커버리지스토어'),
  featuretype: k('피처 타입'), coverage: k('커버리지'), layer: k('레이어'), layergroup: k('레이어 그룹'),
  service: k('서비스 설정'), gridset: k('타일 격자'), tilelayer: k('타일 캐시 정책'), datarule: k('데이터 접근 규칙'), contact: k('담당자 정보'),
};
