import { createHash, randomUUID } from 'node:crypto';
import { nextPublicationStep, publicationRequest, PublicationError, type PublicationRecord } from './publication';
import { k, kf } from '@/lib/i18n/format';

export type PublicationReply = { status: number; text: string; etag?: string; image?: string; resultFingerprint?: string };
export type PublicationTransport = (path: string, init?: { method?: string; body?: string; media?: string; etag?: string; operationKey?: string; lookup?: boolean; operation?: { step: string; config: PublicationRecord['config']; etag?: string } }) => Promise<PublicationReply>;
export function publicationSnapshot(text: string): string {
  const sort = (value: unknown): unknown => Array.isArray(value) ? value.map(sort) : value && typeof value === 'object' ? Object.fromEntries(Object.entries(value).sort(([a], [b]) => a.localeCompare(b)).map(([key, item]) => [key, sort(item)])) : value;
  let canonical = text;
  try { canonical = JSON.stringify(sort(JSON.parse(text))); } catch { /* SLD text */ }
  return createHash('sha256').update(canonical).digest('hex');
}
export const publicationLayerPath = (record: PublicationRecord) => `/rest/workspaces/${record.config.workspace}/layers/${record.config.layer}.json`;
export async function runPublication(record: PublicationRecord, transport: PublicationTransport, save: () => Promise<void>) {
  const step = nextPublicationStep(record);
  if (!step) throw new PublicationError(409, k('모든 발행 단계가 완료됐습니다.'));
  // Each successful resource remains the same before subsequent steps. No existing resource is adopted.
  for (const [completed, receipt] of Object.entries(record.steps)) {
    if (receipt.state !== 'done' || !receipt.snapshot || completed === 'verify') continue;
    const detail = publicationRequest(record.config, completed as typeof step).detail;
    const current = await transport(detail);
    if (current.status !== 200 || publicationSnapshot(current.text) !== receipt.snapshot) throw new PublicationError(409, kf('{0}: 완료된 리소스가 바뀌었습니다. 기존 변경을 확인하세요.', completed));
    if (completed === 'datastore' && (!receipt.etag || current.etag !== receipt.etag)) throw new PublicationError(409, k('저장소의 연결 설정이 바뀌었거나 이전 기록에 연결 지문이 없습니다. 기존 변경을 확인하세요.'));
  }
  const request = publicationRequest(record.config, step);
  const previous = record.steps[step];
  if (step !== 'apply' && step !== 'verify' && !previous?.operationKey) {
    const existing = await transport(request.detail);
    if (previous?.state === 'applied' && existing.status === 200) {
      if (step === 'datastore' && !/^"[0-9a-f]{64}"$/.test(existing.etag ?? '')) throw new PublicationError(409, k('이 Server는 저장소 연결 변경 감지를 지원하지 않습니다.'));
      record.steps[step] = { state: 'done', status: previous.status, snapshot: publicationSnapshot(existing.text), etag: existing.etag, message: k('성공 응답을 기록한 단계의 조회를 복구했습니다.') };
      if (step === 'featuretype') {
        const layer = await transport(publicationLayerPath(record));
        if (layer.status !== 200) throw new PublicationError(layer.status, k('발행된 레이어를 조회하지 못했습니다.'));
        record.layerSnapshot = publicationSnapshot(layer.text);
      }
      record.revision++; await save(); return { step, recovered: true };
    }
    if (existing.status === 200) throw new PublicationError(409, k('같은 이름의 리소스가 있습니다. 결과가 불명확한 실행은 자동 채택하지 않습니다. 다른 이름의 새 발행 기록을 사용하거나 운영자가 확인하세요.'));
    if (existing.status !== 404) throw new PublicationError(existing.status, k('리소스 존재 여부를 확인하지 못했습니다.'));
  }
  let etag: string | undefined;
  if (step === 'apply' && !previous?.operationKey) {
    const layer = await transport(request.detail);
    if (layer.status !== 200 || publicationSnapshot(layer.text) !== record.layerSnapshot) throw new PublicationError(409, k('레이어가 다른 실행에서 수정됐습니다. 현재 내용을 확인한 뒤 기준을 갱신하세요.'));
    if (!layer.etag || !/^"[0-9a-f]{64}"$/.test(layer.etag)) throw new PublicationError(409, k('이 Server는 조건부 레이어 갱신을 지원하지 않습니다. 지원 버전으로 연결하세요.'));
    etag = layer.etag;
  }
  const operationKey = step === 'verify' ? undefined : previous?.operationKey ?? randomUUID();
  etag = previous?.operationKey ? previous.operationEtag : etag;
  record.revision++;
  record.steps[step] = { state: 'pending', operationKey, operationEtag: etag, message: k('같은 멱등성 키로 처리 결과를 확인하고 안전하게 재시도합니다.') };
  await save(); // Failure here means no upstream write.
  let response: PublicationReply;
  try {
    const operation = operationKey ? { step, config: record.config, ...(etag ? { etag } : {}) } : undefined;
    // Reconcile the original receipt before another dispatch. Only a definite
    // 404 permits the same-key retry; lookup failures never become blind writes.
    const receipt = previous?.operationKey ? await transport(request.path, { method: 'GET', operationKey, operation, lookup: true }) : undefined;
    response = receipt && receipt.status !== 404 ? receipt : await transport(request.path, { method: request.method, body: request.body, media: request.media, etag, operationKey, ...(operation ? { operation } : {}) });
  }
  catch { record.steps[step] = { state: 'pending', operationKey, operationEtag: etag, message: k('응답이 불명확합니다. 기록을 조회하고 같은 키로 결과를 확인하세요.') }; await save(); throw new PublicationError(503, k('응답이 불명확합니다. 기록을 다시 조회하세요.')); }
  if (response.status < 200 || response.status >= 300) {
    record.steps[step] = { state: response.status >= 500 ? 'pending' : 'failed', operationKey, operationEtag: etag, status: response.status, message: kf('HTTP {0}. 완료된 단계는 보존됩니다. 같은 키로 이 단계부터 재시도하세요.', response.status) };
    await save(); throw new PublicationError(response.status === 412 ? 409 : response.status, record.steps[step]!.message!);
  }
  record.steps[step] = { state: 'applied', status: response.status, operationKey, operationEtag: etag };
  await save(); // A received success is durable before its readback.
  if (step === 'verify') {
    const failVerification = async (status: number, message: string): Promise<never> => {
      record.steps[step] = { state: 'failed', status, message };
      await save();
      throw new PublicationError(status, message);
    };
    let features: unknown;
    try { features = JSON.parse(response.text).features; } catch { return failVerification(502, k('피처 조회 응답이 JSON이 아닙니다.')); }
    if (!Array.isArray(features)) return failVerification(502, k('피처 조회 응답 형식을 확인하세요.'));
    const image = await transport(`/wms?service=WMS&version=1.1.1&request=GetMap&layers=${record.config.workspace}:${record.config.layer}&styles=&srs=EPSG:4326&bbox=126,36,128,38&width=512&height=320&format=image/png`);
    if (image.status !== 200 || !image.image) return failVerification(image.status >= 400 ? image.status : 502, k('지도 렌더링에 실패했습니다. 피처 조회는 보존되며 확인 단계부터 다시 실행하세요.'));
    record.steps[step] = { state: 'done', status: 200, message: kf('피처 {0}개 조회. 지도 범위 126,36,128,38 (EPSG:4326).', features.length) };
    await save(); return { step, features: features.length, image: image.image };
  }
  const detail = await transport(request.detail);
  if (detail.status !== 200) throw new PublicationError(detail.status, k('쓰기 성공 후 조회에 실패했습니다. 이 단계의 조회부터 복구하세요.'));
  if (step === 'featuretype' && response.resultFingerprint) {
    const resource = JSON.parse(detail.text).featureType;
    if (resource?.name !== record.config.layer || resource?.nativeName !== record.config.table || resource?.srs !== 'EPSG:4326') throw new PublicationError(409, k('피처 발행 이후 원본 테이블 또는 좌표계가 바뀌었습니다. 현재 변경을 확인하세요.'));
  }
  if (response.resultFingerprint && step !== 'featuretype') {
    const current = step === 'workspace' ? publicationSnapshot(JSON.stringify(JSON.parse(detail.text).workspace)) : step === 'style' ? publicationSnapshot(detail.text) : detail.etag;
    if (current !== response.resultFingerprint) throw new PublicationError(409, k('처리 완료 이후 리소스가 바뀌었습니다. 원래 결과를 보존하고 현재 변경을 확인하세요.'));
  }
  if (step === 'datastore' && !/^"[0-9a-f]{64}"$/.test(detail.etag ?? '')) throw new PublicationError(409, k('이 Server는 저장소 연결 변경 감지를 지원하지 않습니다.'));
  record.steps[step] = { state: 'done', status: response.status, snapshot: publicationSnapshot(detail.text), etag: detail.etag, operationKey, operationEtag: etag };
  if (step === 'featuretype' || step === 'apply') {
    const layer = step === 'apply' ? detail : await transport(publicationLayerPath(record));
    if (layer.status !== 200) throw new PublicationError(layer.status, k('레이어 확인에 실패했습니다.'));
    if (step === 'featuretype' && response.resultFingerprint && layer.etag !== response.resultFingerprint) throw new PublicationError(409, k('피처 발행 이후 레이어가 바뀌었습니다. 현재 변경을 확인하세요.'));
    record.layerSnapshot = publicationSnapshot(layer.text);
  }
  await save(); return { step };
}
