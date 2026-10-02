import assert from 'node:assert/strict';
import { describe, it } from 'node:test';

import { announcementImageSrc, bellLabel, forgetDismissed, isDismissed, listOrder, markAllRead, periodText, unreadAnnouncements } from '@/lib/announcement-memory';
import type { Announcement } from '@/lib/tastedev-announcements/announcements';

const one = (id: string, level: Announcement['level'], extra: Partial<Announcement> = {}): Announcement => ({
  id, level, title: id, body: '', url: null, locale: 'ko', startsAt: null, endsAt: null, style: 'banner', imageUrl: null, imageOnly: false, ...extra,
});

describe('announcement memory', () => {
  const items = [one('i1', 'info'), one('u1', 'urgent'), one('p1', 'update'), one('i2', 'info')];

  it('lists every announcement urgent first, then update, then info in server order', () => {
    assert.deepEqual(listOrder(items).map((x) => x.id), ['u1', 'p1', 'i1', 'i2']);
  });

  it('treats any remembered id as dismissed (urgent only gets there through more info)', () => {
    assert.equal(isDismissed(items[1], ['u1']), true);
    assert.equal(isDismissed(items[0], ['i1']), true);
    assert.equal(isDismissed(items[2], ['i1']), false);
  });

  it('serves images through the app server with a cache key that follows the image', () => {
    assert.equal(announcementImageSrc(one('a b', 'info')), null);
    const src = announcementImageSrc(one('a b', 'info', { imageUrl: 'https://tastedev.net/api/announcements/a/image?v=1' }));
    assert.match(src ?? '', /^\/api\/announcements\/image\?id=a%20b&v=[0-9a-z]+$/);
    assert.notEqual(announcementImageSrc(one('a b', 'info', { imageUrl: 'https://tastedev.net/api/announcements/a/image?v=2' })), src);
  });

  it('counts unread as neither read nor dismissed from the strip', () => {
    assert.deepEqual(unreadAnnouncements(items, ['i1'], ['p1']).map((x) => x.id), ['u1', 'i2']);
  });

  it('marks everything read keeping at most 50 ids', () => {
    const before = Array.from({ length: 50 }, (_, n) => `old${n}`);
    const after = markAllRead(before, items);
    assert.equal(after.length, 50);
    assert.deepEqual(after.slice(-4), ['i1', 'u1', 'p1', 'i2']);
    assert.deepEqual(markAllRead(after, items), after);
  });

  it('forgets a dismissed id so the strip shows it again', () => {
    assert.deepEqual(forgetDismissed(['a', 'b', 'c'], 'b'), ['a', 'c']);
  });

  it('names the bell with the unread count', () => {
    assert.equal(bellLabel(0), '공지사항');
    assert.equal(bellLabel(3), '공지사항 (안 읽음 3건)');
  });

  it('formats the period in local time', () => {
    const start = new Date(2026, 8, 25, 0, 0).toISOString();
    const end = new Date(2026, 8, 26, 9, 5).toISOString();
    assert.equal(periodText(start, end), '2026. 9. 25. ~ 2026. 9. 26. 09:05');
    assert.equal(periodText(start, null), '2026. 9. 25. ~');
    assert.equal(periodText(null, end), '~ 2026. 9. 26. 09:05');
    assert.equal(periodText(null, null), null);
    assert.equal(periodText('not a date', null), null);
  });
});
