import { crc32 } from 'node:zlib';

/** 압축하지 않은 zip — 서버끼리 여러 파일을 한 요청으로 넘길 때. 4 GiB 미만(zip64 없음). */
export function storedZip(files: Array<{ name: string; data: Uint8Array<ArrayBuffer> }>): Blob {
  const parts: Array<Uint8Array<ArrayBuffer>> = [];
  const central: Array<Uint8Array<ArrayBuffer>> = [];
  let offset = 0;
  for (const { name, data } of files) {
    const encoded = new TextEncoder().encode(name);
    // 두 머리글이 함께 쓰는 26바이트: 판 2.0 · UTF-8 이름 · 방식 0(저장) · 1980-01-01 · CRC · 크기 둘 · 이름 길이.
    const common = new DataView(new ArrayBuffer(26));
    common.setUint16(0, 20, true);
    common.setUint16(2, 0x0800, true);
    common.setUint16(8, 0x21, true);
    common.setUint32(10, crc32(data), true);
    common.setUint32(14, data.byteLength, true);
    common.setUint32(18, data.byteLength, true);
    common.setUint16(22, encoded.byteLength, true);
    const shared = new Uint8Array(common.buffer);
    const entry = new DataView(new ArrayBuffer(46));
    entry.setUint32(0, 0x02014b50, true);
    entry.setUint16(4, 20, true);
    new Uint8Array(entry.buffer).set(shared, 6);
    entry.setUint32(42, offset, true);
    central.push(new Uint8Array(entry.buffer), encoded);
    parts.push(new Uint8Array([0x50, 0x4b, 0x03, 0x04]), shared, encoded, data);
    offset += 30 + encoded.byteLength + data.byteLength;
  }
  const size = central.reduce((sum, one) => sum + one.byteLength, 0);
  const end = new DataView(new ArrayBuffer(22));
  end.setUint32(0, 0x06054b50, true);
  end.setUint16(8, files.length, true);
  end.setUint16(10, files.length, true);
  end.setUint32(12, size, true);
  end.setUint32(16, offset, true);
  return new Blob([...parts, ...central, new Uint8Array(end.buffer)], { type: 'application/zip' });
}
