import { z } from 'zod';
import type { ResourceId } from './resources';
import { isStyleResource } from './resources';
import { k, kf } from '@/lib/i18n/format';
import { isMbStyle } from './style-format';

const safeName = z.string().trim().min(1).max(160).regex(/^[^/\\?#%&]+$/, k('이름에 경로 또는 쿼리 문자를 사용할 수 없습니다.'));
const jsonObject = z.record(z.string(), z.unknown());

export const scopeSchema = z.object({
  workspace: safeName.optional(),
  store: safeName.optional(),
});

export const catalogMutationSchema = z.object({
  resource: z.string(),
  name: safeName.optional(),
  payload: z.union([jsonObject, z.string().max(512_000)]),
});

export function validateResourceName(value: unknown): string {
  return safeName.parse(value);
}

export function validateResourcePayload(resource: ResourceId, value: unknown): unknown {
  // 스타일은 SLD 원문이나 MBStyle(JSON, 서버가 SLD 로 바꾼다).
  if (isStyleResource(resource)) return z.string().min(20).max(512_000).refine((text) => /<(?:[A-Za-z_][\w.-]*:)?StyledLayerDescriptor(?=[\s/>])/.test(text) || isMbStyle(text), k('SLD 루트 요소나 MBStyle(layers 가 있는 JSON)이 필요합니다.')).parse(value);
  const wrapper: Record<ResourceId, string> = {
    workspaces: 'workspace', namespaces: 'namespace', datastores: 'dataStore', 'feature-types': 'featureType',
    layers: 'layer', styles: 'style', 'global-styles': 'style', 'layer-groups': 'layerGroup', 'global-layer-groups': 'layerGroup', 'coverage-stores': 'coverageStore', coverages: 'coverage',
  };
  return jsonObject.refine((object) => object[wrapper[resource]] && typeof object[wrapper[resource]] === 'object', kf('{0} wrapper가 필요합니다.', wrapper[resource])).parse(value);
}

export const dangerConfirmationSchema = z.object({ confirmation: z.enum(['RELOAD', 'RESET']) });
