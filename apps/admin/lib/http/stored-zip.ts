import { crc32 } from 'node:zlib';

export type ZipSource = { name: string; data: AsyncIterable<Uint8Array> };

const UINT32 = 0xffff_ffff;

/** 압축하지 않은 zip 을 흘려보낸다 — 서버끼리 여러 파일을 한 요청으로 넘길 때. 크기와 CRC 는 파일 뒤에 적는다(data descriptor). 4 GiB 미만(zip64 없음). */
export async function* storedZip(files: Iterable<ZipSource>): AsyncGenerator<Uint8Array> {
  const central: Uint8Array[] = [];
  let offset = 0;
  let count = 0;
  for (const { name, data } of files) {
    const encoded = new TextEncoder().encode(name);
    const start = offset;
    // 두 머리글이 함께 쓰는 26바이트: 판 2.0 · UTF-8 이름과 뒤에 적는 크기 · 방식 0(저장) · 1980-01-01 · CRC · 크기 둘 · 이름 길이.
    const common = (crc: number, size: number) => {
      const view = new DataView(new ArrayBuffer(26));
      view.setUint16(0, 20, true);
      view.setUint16(2, 0x0808, true);
      view.setUint16(8, 0x21, true);
      view.setUint32(10, crc, true);
      view.setUint32(14, size, true);
      view.setUint32(18, size, true);
      view.setUint16(22, encoded.byteLength, true);
      return new Uint8Array(view.buffer);
    };
    yield Buffer.concat([Buffer.from([0x50, 0x4b, 0x03, 0x04]), common(0, 0), encoded]);
    offset += 30 + encoded.byteLength;
    let crc = 0;
    let size = 0;
    for await (const chunk of data) {
      crc = crc32(chunk, crc);
      size += chunk.byteLength;
      if (offset + size >= UINT32) throw new RangeError('zip over 4 GiB');
      yield chunk;
    }
    const descriptor = new DataView(new ArrayBuffer(16));
    descriptor.setUint32(0, 0x08074b50, true);
    descriptor.setUint32(4, crc, true);
    descriptor.setUint32(8, size, true);
    descriptor.setUint32(12, size, true);
    yield new Uint8Array(descriptor.buffer);
    offset += size + 16;
    const entry = new DataView(new ArrayBuffer(46));
    entry.setUint32(0, 0x02014b50, true);
    entry.setUint16(4, 20, true);
    new Uint8Array(entry.buffer).set(common(crc, size), 6);
    entry.setUint32(42, start, true);
    central.push(new Uint8Array(entry.buffer), encoded);
    count += 1;
  }
  const directory = Buffer.concat(central);
  const end = new DataView(new ArrayBuffer(22));
  end.setUint32(0, 0x06054b50, true);
  end.setUint16(8, count, true);
  end.setUint16(10, count, true);
  end.setUint32(12, directory.byteLength, true);
  end.setUint32(16, offset, true);
  yield directory;
  yield new Uint8Array(end.buffer);
}
