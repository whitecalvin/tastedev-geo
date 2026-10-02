import assert from 'node:assert/strict';
import { afterEach, beforeEach, describe, it, mock } from 'node:test';

import { clearAnnouncementCachesForTest, serverAnnouncementImage, serverAnnouncements } from '@/lib/announcements-server';

const PNG = new Uint8Array([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 1, 2, 3]);
const LIST = {
  announcements: [
    { id: 'a', level: 'info', title: '그림 공지', imageUrl: '/api/announcements/a/image?v=0123456789ab', imageOnly: true },
    { id: 'b', level: 'info', title: '글 공지' },
  ],
};

describe('announcement app server', () => {
  let asked: string[];
  beforeEach(() => {
    clearAnnouncementCachesForTest();
    delete process.env.TASTEDEV_ANNOUNCEMENTS_URL;
    asked = [];
    mock.method(globalThis, 'fetch', async (url: string | URL) => {
      const text = String(url);
      asked.push(text);
      if (text.includes('/image')) return new Response(PNG, { status: 200 });
      return new Response(JSON.stringify(LIST), { status: 200 });
    });
  });
  afterEach(() => {
    mock.restoreAll();
    clearAnnouncementCachesForTest();
  });

  it('asks tastedev.net for TASTEGEO, resolves relative image addresses and caches the list', async () => {
    const items = await serverAnnouncements();
    assert.equal(items[0]?.imageUrl, 'https://tastedev.net/api/announcements/a/image?v=0123456789ab');
    assert.equal(items[0]?.imageOnly, true);
    await serverAnnouncements();
    assert.deepEqual(asked, ['https://tastedev.net/api/announcements?product=tastegeo&locale=ko']);
  });

  it('fetches only images of listed announcements, once per cache period', async () => {
    const image = await serverAnnouncementImage('a');
    assert.equal(image?.type, 'image/png');
    assert.deepEqual(Array.from(image?.bytes ?? []), Array.from(PNG));
    await serverAnnouncementImage('a');
    assert.deepEqual(asked.filter((url) => url.includes('/image')), ['https://tastedev.net/api/announcements/a/image?v=0123456789ab']);
    assert.equal(await serverAnnouncementImage('b'), null);
    assert.equal(await serverAnnouncementImage('https://evil.example/x.png'), null);
    assert.equal(asked.filter((url) => url.includes('/image')).length, 1);
  });
});
