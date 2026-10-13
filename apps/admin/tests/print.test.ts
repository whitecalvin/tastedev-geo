import assert from 'node:assert/strict';
import { describe, it } from 'node:test';
import { DEFAULT_PRINT_OPTIONS, mapFrameMm, paperMm, printFrame, printOptionsProblem, printRequestBody, scaleText } from '@/lib/tastegeo/print';

describe('map printing', () => {
  it('lays out the map frame like the server', () => {
    assert.deepEqual(paperMm('A4', 'portrait'), [210, 297]);
    assert.deepEqual(paperMm('A3', 'landscape'), [420, 297]);
    // A4 가로, 범례 있음, 제목 없음: 297 − 20 − 53 = 224, 210 − 20 − 14 = 176
    assert.deepEqual(mapFrameMm(DEFAULT_PRINT_OPTIONS), [224, 176]);
    assert.deepEqual(mapFrameMm({ ...DEFAULT_PRINT_OPTIONS, title: '도로', comment: '설명', legend: false }), [277, 176 - 21]);
    assert.deepEqual(mapFrameMm({ ...DEFAULT_PRINT_OPTIONS, comment: '제목 없이 설명만' }), [224, 176]);
  });

  it('fits the frame to the map or sizes it at the chosen scale', () => {
    const fitted = printFrame([1000, 800], 10, [0, 0], DEFAULT_PRINT_OPTIONS);
    assert.ok(fitted);
    assert.ok(Math.abs(fitted.width / fitted.height - 224 / 176) < 1e-9);
    assert.ok(fitted.width <= 900 + 1e-9 && fitted.height <= 720 + 1e-9);
    assert.ok(Math.abs(fitted.left - (1000 - fitted.width) / 2) < 1e-9);
    // 축척 = 지면 너비(m) / 종이 너비(m)
    assert.ok(Math.abs(fitted.scale - (fitted.width * 10) / 0.224) < 1e-6);
    assert.ok(Math.abs(fitted.bbox[2] - fitted.bbox[0] - fitted.width * 10) < 1e-6);

    const fixed = printFrame([1000, 800], 10, [100, 200], { ...DEFAULT_PRINT_OPTIONS, scale: 25000 });
    assert.ok(fixed);
    // 224 mm × 25,000 = 5,600 m = 560 px at 10 m/px
    assert.ok(Math.abs(fixed.width - 560) < 1e-9);
    assert.deepEqual(fixed.bbox.map((value) => Math.round(value)), [-2700, -2000, 2900, 2400]);
    assert.equal(fixed.scale, 25000);
    assert.equal(printFrame([0, 0], 10, [0, 0], DEFAULT_PRINT_OPTIONS), null);
  });

  it('checks the options and writes the server document', () => {
    assert.equal(scaleText(25000), '1:25,000');
    assert.equal(printOptionsProblem(DEFAULT_PRINT_OPTIONS), null);
    assert.ok(printOptionsProblem({ ...DEFAULT_PRINT_OPTIONS, dpi: 600 }));
    assert.ok(printOptionsProblem({ ...DEFAULT_PRINT_OPTIONS, scale: 5 }));
    const frame = printFrame([1000, 800], 10, [0, 0], { ...DEFAULT_PRINT_OPTIONS, scale: 5000 });
    assert.ok(frame);
    const body = printRequestBody({ layers: ['demo:roads'], styles: [''], frame, options: { ...DEFAULT_PRINT_OPTIONS, scale: 5000, title: ' 도로망 ' }, time: '2026-10-01', legendTitle: '범례' });
    assert.equal(body.crs, 'EPSG:3857');
    assert.equal(body.scale, 5000);
    assert.equal(body.title, '도로망');
    assert.equal(body.time, '2026-10-01');
    assert.equal(body.legendTitle, '범례');
    assert.equal('comment' in body, false);
    assert.equal('scale' in printRequestBody({ layers: ['a:b'], styles: [''], frame, options: DEFAULT_PRINT_OPTIONS, legendTitle: 'Legend' }), false);
  });
});
