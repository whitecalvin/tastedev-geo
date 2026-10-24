import { k, kf } from '@/lib/i18n/format';
import { createLatestRequest } from './latest-request';
// WMS 그림 받기 — 지도 미리보기와 레이어 상세가 함께 쓴다(브라우저 전용).
// 그림이 아닌 응답(레이어 없음 · ServiceException · 서버 꺼짐)을 OpenLayers 가 풀다가 콘솔 오류
// (EncodingError: The source image cannot be decoded)를 남기지 않게, 직접 받아 빈 그림을 넣고 서버의 오류 글을 알린다.

/** 1×1 투명 PNG — 그림이 아닌 WMS 응답 자리에 넣는다. */
export const BLANK_PNG = 'data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNkYAAAAAYAAjCB0C8AAAAASUVORK5CYII=';

/** WMS 오류 응답(ServiceException XML · JSON · 글)에서 사람이 읽을 한 줄을 뽑는다. */
export function wmsErrorText(text: string): string {
  const exception = text.match(/<(?:ows:)?(?:ServiceException|ExceptionText)[^>]*>([\s\S]*?)<\//i)?.[1];
  let message = exception ?? '';
  if (!message) { try { message = String((JSON.parse(text) as { message?: unknown }).message ?? ''); } catch { message = text.startsWith('<') ? '' : text; } }
  return message.replace(/\s+/g, ' ').trim().slice(0, 200);
}

type ImageWrapper = import('ol/Image').default;

/** ImageWMS 의 setImageLoadFunction 에 넘길 함수. 실패하면 onError(사람이 읽을 까닭)를 부른다. */
export function wmsImageLoader(onError: (message: string) => void, options: { headers?: HeadersInit; isCurrent?: () => boolean } = {}) {
  const requests = createLatestRequest();
  let objectUrl: string | null = null;
  let activeImage: ImageWrapper | null = null;
  let activeRequest: ReturnType<typeof requests.begin> | null = null;
  const release = () => { if (objectUrl) URL.revokeObjectURL(objectUrl); objectUrl = null; };
  const load = (wrapper: ImageWrapper, src: string) => {
    const request = requests.begin();
    activeImage = wrapper; activeRequest = request;
    release();
    const current = () => request.isCurrent() && (options.isCurrent?.() ?? true);
    const image = wrapper.getImage() as HTMLImageElement;
    void fetch(src, { cache: 'no-store', headers: options.headers, signal: request.signal }).then(async (response) => {
      if (!current()) return;
      const type = response.headers.get('content-type') ?? '';
      if (response.ok && type.startsWith('image/')) {
        const blob = await response.blob();
        if (!current()) return;
        const url = URL.createObjectURL(blob);
        objectUrl = url;
        image.addEventListener('load', () => { URL.revokeObjectURL(url); if (objectUrl === url) objectUrl = null; }, { once: true });
        image.src = url;
        return;
      }
      const text = await response.text().catch(() => '');
      if (!current()) return;
      const reason = wmsErrorText(text) || (response.ok ? kf('그림이 아닌 응답({0})', type.split(';')[0] || k('형식 없음')) : `HTTP ${response.status}`);
      onError(kf('WMS 지도를 불러오지 못했습니다 — {0}', reason));
      image.src = BLANK_PNG;
    }).catch(() => {
      if (!current()) return;
      onError(k('WMS 지도를 불러오지 못했습니다. 서버 연결을 확인하세요.'));
      image.src = BLANK_PNG;
    });
  };
  return Object.assign(load, {
    isCurrent: (image: ImageWrapper) => activeImage === image && Boolean(activeRequest?.isCurrent()) && (options.isCurrent?.() ?? true),
    cancel() { requests.cancel(); activeImage = null; release(); },
  });
}
