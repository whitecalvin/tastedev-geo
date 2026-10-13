// 지도 인쇄 — 지도 미리보기에서 용지 · 방향 · 축척을 골라 서버(TASTEGEO)의 POST /rest/print 로 PDF 를 받는다.
// 지도 위의 인쇄 틀은 서버의 쪽 배치(crates/tastegeo-server/src/print.rs 의 layout)와 같은 계산으로 그린다.
// 브라우저에서도 쓰므로 node 모듈을 가져오지 않는다.

import { k } from '@/lib/i18n/format';

export type Paper = 'A4' | 'A3';
export type Orientation = 'portrait' | 'landscape';
export type PrintOptions = {
  paper: Paper;
  orientation: Orientation;
  /** 축척 분모(25000 = 1:25,000), 0 이면 지도 화면에 맞춘다. */
  scale: number;
  dpi: number;
  title: string;
  comment: string;
  legend: boolean;
  scaleBar: boolean;
  northArrow: boolean;
};

export const DEFAULT_PRINT_OPTIONS: PrintOptions = { paper: 'A4', orientation: 'landscape', scale: 0, dpi: 150, title: '', comment: '', legend: true, scaleBar: true, northArrow: true };
export const PRINT_SCALES = [500, 1000, 2500, 5000, 10000, 25000, 50000, 100000, 250000, 500000, 1000000, 5000000];
export const PRINT_DPIS = [96, 150, 200, 300];

const MARGIN = 10;
const TITLE = 12;
const COMMENT = 6;
const FOOTER = 11;
const LEGEND = 50;
const GAP = 3;

/** 용지 크기(mm, 가로 · 세로). */
export function paperMm(paper: Paper, orientation: Orientation): [number, number] {
  const [short, long] = paper === 'A3' ? [297, 420] : [210, 297];
  return orientation === 'portrait' ? [short, long] : [long, short];
}

/** 쪽 안에서 지도가 차지하는 칸(mm, 가로 · 세로) — 서버의 배치와 같다. */
export function mapFrameMm(options: PrintOptions): [number, number] {
  const [width, height] = paperMm(options.paper, options.orientation);
  const titleHeight = options.title.trim() ? TITLE + (options.comment.trim() ? COMMENT : 0) + GAP : 0;
  const mapWidth = width - 2 * MARGIN - (options.legend ? LEGEND + GAP : 0);
  const mapHeight = height - 2 * MARGIN - titleHeight - FOOTER - GAP;
  return [mapWidth, mapHeight];
}

export type PrintFrame = {
  /** 지도 화면 위 틀(px). */
  left: number; top: number; width: number; height: number;
  /** 인쇄할 범위(EPSG:3857)와 축척 분모. */
  bbox: [number, number, number, number];
  scale: number;
};

/**
 * 지도 화면(px 크기 · 해상도 m/px · 가운데)에서 인쇄 틀. 축척을 고르면 그 축척의 크기로, 아니면 화면의 90% 안에 맞춘다.
 * 해상도는 EPSG:3857 의 m/px(서버도 같은 값으로 축척을 셈한다).
 */
export function printFrame(size: [number, number], resolution: number, center: [number, number], options: PrintOptions): PrintFrame | null {
  const [frameWidth, frameHeight] = mapFrameMm(options);
  if (!(size[0] > 0 && size[1] > 0 && resolution > 0 && frameWidth > 0 && frameHeight > 0)) return null;
  let width: number;
  let height: number;
  if (options.scale > 0) {
    width = (frameWidth / 1000) * options.scale / resolution;
    height = (frameHeight / 1000) * options.scale / resolution;
  } else {
    const fit = Math.min((size[0] * 0.9) / frameWidth, (size[1] * 0.9) / frameHeight);
    width = frameWidth * fit;
    height = frameHeight * fit;
  }
  const halfX = (width * resolution) / 2;
  const halfY = (height * resolution) / 2;
  return {
    left: (size[0] - width) / 2,
    top: (size[1] - height) / 2,
    width,
    height,
    bbox: [center[0] - halfX, center[1] - halfY, center[0] + halfX, center[1] + halfY],
    scale: options.scale > 0 ? options.scale : (width * resolution) / (frameWidth / 1000),
  };
}

/** `1:25,000`. */
export function scaleText(scale: number): string {
  return `1:${Math.round(scale).toLocaleString('en-US')}`;
}

/** 보내기 전 검사 — 틀리면 까닭(한국어 원문), 맞으면 null. */
export function printOptionsProblem(options: PrintOptions): string | null {
  if (options.title.length > 120) return k('제목은 120자까지입니다.');
  if (options.comment.length > 300) return k('설명은 300자까지입니다.');
  if (options.scale !== 0 && !(options.scale >= 100 && options.scale <= 100_000_000)) return k('축척이 올바르지 않습니다.');
  if (!(options.dpi >= 72 && options.dpi <= 300)) return k('해상도는 72~300 DPI 입니다.');
  return null;
}

/** 서버(/rest/print)에 보낼 문서. */
export function printRequestBody(input: { layers: string[]; styles: string[]; frame: PrintFrame; options: PrintOptions; time?: string; legendTitle: string }): Record<string, unknown> {
  const { options } = input;
  return {
    layers: input.layers,
    styles: input.styles,
    bbox: input.frame.bbox,
    crs: 'EPSG:3857',
    ...(options.scale > 0 ? { scale: options.scale } : {}),
    paper: options.paper,
    orientation: options.orientation,
    dpi: options.dpi,
    ...(options.title.trim() ? { title: options.title.trim() } : {}),
    ...(options.comment.trim() ? { comment: options.comment.trim() } : {}),
    legend: options.legend,
    legendTitle: input.legendTitle,
    scaleBar: options.scaleBar,
    northArrow: options.northArrow,
    ...(input.time ? { time: input.time } : {}),
  };
}
