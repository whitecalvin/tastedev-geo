import { expect, test } from '@playwright/test';
import { chooseConnection, chooseTasteGeo, login, MOCK_PORT, open } from './fixtures';

// 관리 콘솔의 큰 흐름 — 로그인, 연결 고르기, 대시보드, 트리로 카탈로그 열기, 탭, SLD 편집기, 역할, 감사 기록.

test('로그인하면 연결을 고르고 대시보드가 열린다', async ({ page }) => {
  await login(page);
  await chooseConnection(page);
  await expect(page.getByText('시험 GeoServer').first()).toBeVisible();
});

test('틀린 비밀번호는 로그인 화면에 오류를 보인다', async ({ page }) => {
  await page.goto('/login');
  await page.getByLabel('관리자 아이디').fill('e2e-admin');
  await page.getByLabel('비밀번호').fill('wrong-password-123456');
  await page.getByRole('button', { name: '로그인', exact: true }).click();
  await expect(page.getByRole('alert')).toContainText('올바르지 않습니다');
});

test('워크스페이스 목록과 탭', async ({ page }) => {
  await login(page);
  await chooseConnection(page);
  await open(page, '/admin/catalog/workspaces');
  await expect(page.getByRole('main').getByText('topp', { exact: true }).first()).toBeVisible();
  await expect(page.getByRole('tab', { name: /워크스페이스/ })).toBeVisible();
  // 미리보기 탭 — 다른 화면을 열면 그 자리를 바꾼다(고정하지 않은 탭).
  await open(page, '/admin/catalog/styles');
  await expect(page.getByRole('main').getByRole('button', { name: 'styles-1', exact: true })).toBeVisible();
  await expect(page.getByRole('tab', { name: /스타일/ }).first()).toBeVisible();
});

test('클러스터 서버마다 주소와 준비 상태를 보인다', async ({ page }) => {
  await login(page);
  await chooseTasteGeo(page, '클러스터용 TASTEGEO');
  await open(page, '/admin/system/operations');
  await expect(page.getByRole('row', { name: /geo-1.*10\.0\.0\.11:8081.*준비됨/ })).toBeVisible();
  await expect(page.getByRole('row', { name: /geo-2.*10\.0\.0\.12:8081.*요청을 받지 않음/ })).toBeVisible();
});

test('SLD 편집기는 서버의 SLD 를 불러온다', async ({ page }) => {
  await login(page);
  await chooseConnection(page);
  await open(page, '/admin/catalog/styles/edit?name=point');
  const code = page.getByLabel('SLD 코드');
  await expect(code).toHaveValue(/StyledLayerDescriptor/);
  // 서식 있는 편집: 뒤에 깐 구문 강조가 태그를 칠하고, 편집 칸은 글자만 투명하다.
  await expect(page.locator('pre .xml-tag').first()).toBeVisible();
  expect(await code.evaluate((element) => getComputedStyle(element).color)).toBe('rgba(0, 0, 0, 0)');
  // 높이는 화면(스크롤 영역) 아래 끝 가까이까지 채운다.
  const box = await code.boundingBox();
  const viewport = page.viewportSize();
  expect(box && viewport && box.y + box.height).toBeGreaterThan((viewport?.height ?? 0) - 140);
});

test('읽기 전용 운영자는 바꾸지 못하고, 감사 기록에 남는다', async ({ page, browser }) => {
  await login(page);
  await open(page, '/admin/system/users');
  await page.getByRole('button', { name: '계정 더하기' }).click();
  await page.getByLabel('아이디').fill('e2e-viewer');
  const password = await page.getByLabel('첫 비밀번호').inputValue();
  await page.getByRole('button', { name: '만들기' }).click();
  await expect(page.getByText('「e2e-viewer」 계정을 만들었습니다')).toBeVisible();

  const viewerContext = await browser.newContext();
  const viewer = await viewerContext.newPage();
  await login(viewer, 'e2e-viewer', password);
  await chooseConnection(viewer);
  await expect(viewer.getByRole('banner').getByText('읽기 전용')).toBeVisible();
  const status = await viewer.evaluate(async () => (await fetch('/api/tastegeo/catalog/workspaces', {
    method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ workspace: { name: 'nope' } }),
  })).status);
  expect(status).toBe(403);
  await viewerContext.close();

  // 계정을 만든 기록에는 보낸 내용이 남고 비밀번호는 가려진다.
  const audit = await (await page.request.get('/api/audit?limit=50')).json() as { entries: Array<{ action: string; target: string; detail?: { after?: string } }> };
  const created = audit.entries.find((entry) => entry.action === 'POST' && entry.target === '/api/users');
  expect(created?.detail?.after).toContain('"password": "***"');
  expect(created?.detail?.after).toContain('e2e-viewer');
  await open(page, '/admin/system/audit');
  await expect(page.getByRole('main')).toContainText('e2e-viewer');
  await expect(page.getByRole('main')).toContainText('거부');
});

test('영어를 고르면 로그인 · 대시보드 · 서버 응답 글이 영어로, 그리기 어긋남 없이', async ({ page, context }) => {
  const errors: string[] = [];
  page.on('console', (message) => { if (message.type() === 'error' && /hydrat/i.test(message.text())) errors.push(message.text()); });
  await context.addCookies([{ name: 'tastegeo_admin_lang', value: 'en', domain: 'localhost', path: '/' }]);
  await page.goto('/login');
  await expect(page.getByRole('button', { name: 'Sign in', exact: true })).toBeVisible();
  await page.getByLabel('Admin ID').fill('e2e-admin');
  await page.getByLabel('Password').fill('e2e-only-password-0123456789');
  await page.getByRole('button', { name: 'Sign in', exact: true }).click();
  await page.waitForURL(/\/admin\//);
  await chooseConnection(page, { choose: 'Choose a connection to use', dashboard: 'Dashboard' });
  await expect(page).toHaveTitle(/Dashboard/);
  await open(page, '/admin/system/logs');
  await expect(page.getByRole('heading', { name: 'Server log' })).toBeVisible();
  const manifest = await (await page.request.get('/manifest.webmanifest')).json();
  expect(manifest.lang).toBe('en');
  expect(manifest.description).not.toMatch(/[가-힣]/);
  expect(errors).toEqual([]);
});

test('레이어를 양식으로 고치면 문서가 바뀌고 감사에 전 · 후가 남는다', async ({ page }) => {
  await login(page);
  await chooseTasteGeo(page, '양식용 TASTEGEO');
  await open(page, '/admin/catalog/layers?workspace=topp');
  await page.getByRole('main').getByRole('button', { name: 'layers-1', exact: true }).click();
  await page.getByRole('button', { name: '수정', exact: true }).click();
  const dialog = page.getByRole('dialog');
  await expect(dialog.getByRole('tab', { name: '양식' })).toHaveAttribute('aria-selected', 'true');
  const style = dialog.getByLabel('기본 스타일');
  await expect(style).toHaveValue('line');
  await style.fill('point');
  // 고급(JSON) 탭으로 가면 양식에서 바꾼 값이 문서에 들어 있다.
  await dialog.getByRole('tab', { name: '고급(JSON)' }).click();
  await expect(dialog.getByRole('textbox')).toHaveValue(/"name": "point"/);
  await dialog.getByRole('tab', { name: '양식' }).click();
  await dialog.getByRole('button', { name: '저장', exact: true }).click();
  await expect(page.getByText('레이어을(를) 저장했습니다.')).toBeVisible();
  const audit = await (await page.request.get('/api/audit?limit=20')).json() as { entries: Array<{ action: string; target: string; detail?: { before?: string; after?: string } }> };
  const edit = audit.entries.find((entry) => entry.action === 'PUT' && entry.target.startsWith('/api/tastegeo/catalog/layers/layers-1'));
  expect(edit?.detail?.before).toContain('"line"');
  expect(edit?.detail?.after).toContain('"point"');
});

test('연결 트리를 키보드로 다닌다 — 화살표 · Home · End · 펼치고 접기', async ({ page }) => {
  await login(page);
  await chooseConnection(page);
  const tree = page.getByRole('tree', { name: '연결 트리' });
  const connection = tree.locator('[data-server]').first();
  const item = tree.locator('li[role="treeitem"]:has(> div [data-server])').first();
  const focusedLabel = () => page.evaluate(() => (document.activeElement as HTMLElement | null)?.dataset.treeLabel ?? null);
  await connection.focus();
  await page.keyboard.press('ArrowUp');
  expect(await focusedLabel()).toBe('서버');
  await page.keyboard.press('ArrowDown');
  expect(await focusedLabel()).toBe('시험 GeoServer');
  // 쓰는 연결은 펼쳐져 있다 — → 는 첫 아이로, ← 는 부모로, 다시 ← 는 접기.
  await expect(item).toHaveAttribute('aria-expanded', 'true');
  await expect(tree.locator('[data-node]').first()).toBeVisible();
  await page.keyboard.press('ArrowRight');
  expect(await page.evaluate(() => document.activeElement?.hasAttribute('data-node'))).toBe(true);
  await page.keyboard.press('ArrowLeft');
  expect(await focusedLabel()).toBe('시험 GeoServer');
  await page.keyboard.press('ArrowLeft');
  await expect(item).toHaveAttribute('aria-expanded', 'false');
  await expect(tree.locator('[data-node]')).toHaveCount(0);
  await page.keyboard.press('ArrowRight');
  await expect(item).toHaveAttribute('aria-expanded', 'true');
  await expect(tree.locator('[data-node]').first()).toBeVisible();
  await page.keyboard.press('End');
  // 다른 시험이 더한 연결이 있으면 마지막 줄은 그 연결이다.
  expect(await page.evaluate(() => [...document.querySelectorAll('[data-tree-row]')].at(-1) === document.activeElement)).toBe(true);
  await page.keyboard.press('Home');
  expect(await focusedLabel()).toBe('서버');
  // Tab 자리는 줄 하나뿐 — 마지막에 머문 줄.
  await page.keyboard.press('ArrowDown');
  await expect(tree.locator('[data-tree-row][tabindex="0"]')).toHaveCount(1);
  await expect(tree.locator('[data-tree-row][tabindex="0"]')).toHaveAttribute('data-tree-label', '시험 GeoServer');
  await page.keyboard.press('Tab');
  expect(await page.evaluate(() => document.activeElement?.hasAttribute('data-tree-row'))).toBe(false);
  await page.keyboard.press('Shift+Tab');
  expect(await focusedLabel()).toBe('시험 GeoServer');
});

test('모니터링 화면은 레이어별 통계와 느린 요청을 보인다', async ({ page }) => {
  await login(page);
  await chooseConnection(page);
  await open(page, '/admin/system/monitor');
  const layers = page.getByRole('region', { name: '레이어별 통계' });
  await expect(layers.getByRole('cell', { name: 'topp:layers-1' })).toBeVisible();
  await expect(layers).toContainText('50ms');
  await expect(layers).toContainText('250ms');
  await expect(layers).toContainText('75% · 4');
  const slow = page.getByRole('region', { name: '느린 요청', exact: true }).last();
  await expect(slow).toContainText('GetMap');
  await expect(slow).toContainText('e2e-slow-1');
});

test('알림 규칙을 저장하면 남고, 웹훅 주소는 감사 기록에서 가려진다', async ({ page }) => {
  await login(page);
  await chooseConnection(page);
  await open(page, '/admin/system/alerts');
  await expect(page.getByRole('heading', { name: '알림', exact: true })).toBeVisible();
  await page.getByRole('button', { name: '규칙 더하기' }).click();
  const rules = page.getByRole('region', { name: '알림 규칙' });
  await rules.getByRole('combobox', { name: '종류' }).selectOption('unreachable');
  await expect(rules.getByRole('spinbutton', { name: '임계값' })).toHaveValue('3');
  await page.getByLabel('웹훅 주소').fill('https://hooks.example.invalid/alerts?token=e2e-secret');
  await page.getByRole('button', { name: '저장', exact: true }).click();
  await expect(page.getByText('알림 설정을 저장했습니다.', { exact: false })).toBeVisible();
  await page.reload();
  await expect(page.getByRole('region', { name: '알림 규칙' }).getByRole('combobox', { name: '종류' })).toHaveValue('unreachable');
  const audit = await (await page.request.get('/api/audit?limit=20')).json() as { entries: Array<{ action: string; target: string; detail?: { after?: string } }> };
  const saved = audit.entries.find((entry) => entry.action === 'PUT' && entry.target === '/api/alerts');
  expect(saved?.detail?.after).toContain('"webhookUrl": "***"');
  expect(saved?.detail?.after).not.toContain('e2e-secret');
  // 규칙을 지우고 저장해 다른 시험에 남기지 않는다.
  await page.getByRole('button', { name: '규칙 지우기' }).click();
  await page.getByLabel('웹훅 주소').fill('');
  await page.getByRole('button', { name: '저장', exact: true }).click();
  await expect(page.getByText('규칙이 없습니다.', { exact: false })).toBeVisible();
});

test('벡터 타일을 주는 레이어는 상세 화면에서 MVT 로 미리 본다', async ({ page }) => {
  await login(page);
  await chooseConnection(page);
  const tile = page.waitForResponse((response) => response.url().includes('/api/tastegeo/vector-tile?layer=topp%3Alayers-1') && response.status() === 200);
  await open(page, '/admin/catalog/layers/view?workspace=topp&name=layers-1');
  await expect(page.getByRole('heading', { name: '벡터 타일' })).toBeVisible();
  const response = await tile;
  expect(response.headers()['content-type']).toContain('application/vnd.mapbox-vector-tile');
  await expect(page.getByText('타일을 받지 못했습니다.')).toHaveCount(0);
});

test('타일 캐시 화면은 타일 격자를 보인다(GeoServer 연결은 읽기만)', async ({ page }) => {
  await login(page);
  await chooseConnection(page);
  await open(page, '/admin/tile-cache');
  const grids = page.getByRole('region', { name: '타일 격자', exact: true }).last();
  await expect(grids.getByRole('cell', { name: /city-5186/ })).toBeVisible();
  await expect(grids).toContainText('EPSG:900913');
  await expect(grids).toContainText('2,048 → 0.5');
  await expect(page.getByRole('button', { name: '격자 더하기' })).toHaveCount(0);
});

test('로그인 화면의 언어 메뉴는 상표와 겹치지 않고, 고르면 그 언어로 바뀐다', async ({ page }) => {
  await page.goto('/login');
  const summary = page.locator('summary', { hasText: /KO|EN/ }).first();
  await expect(summary).toBeVisible();
  const heading = page.getByRole('heading', { level: 1 });
  const theme = page.getByRole('button', { name: /테마|theme/i });
  const [menuBox, headingBox, themeBox, cardBox] = await Promise.all([summary.boundingBox(), heading.boundingBox(), theme.boundingBox(), page.locator('main > div').boundingBox()]);
  // 언어 · 테마 단추는 상표 줄 위에 있고, 카드 안에 들어 있다.
  expect(menuBox!.y + menuBox!.height).toBeLessThanOrEqual(headingBox!.y + 1);
  expect(themeBox!.x + themeBox!.width).toBeLessThanOrEqual(cardBox!.x + cardBox!.width + 1);
  await summary.click();
  const menu = page.getByRole('menu');
  await expect(menu.getByRole('menuitemradio')).toHaveCount(26);
  // 확인 캡처(E2E_SCREENSHOT_DIR 이 있을 때만).
  if (process.env.E2E_SCREENSHOT_DIR) await page.screenshot({ path: `${process.env.E2E_SCREENSHOT_DIR}/login-language-menu.png` });
  await menu.getByRole('menuitemradio', { name: 'Suomi' }).click();
  await expect(page.getByRole('button', { name: 'Kirjaudu' })).toBeVisible();
  await expect(page.locator('summary', { hasText: 'FI' })).toBeVisible();
  if (process.env.E2E_SCREENSHOT_DIR) await page.screenshot({ path: `${process.env.E2E_SCREENSHOT_DIR}/login-finnish.png` });
  await page.context().clearCookies({ name: 'tastegeo_admin_lang' });
});

test('트리에서 고른 워크스페이스는 상세 창 대신 표의 줄을 칠한다', async ({ page }) => {
  await login(page);
  await chooseConnection(page);
  await open(page, '/admin/catalog/workspaces?name=topp');
  await expect(page.locator('tr[data-row="topp"][aria-current="true"]')).toBeVisible();
  await expect(page.getByRole('complementary', { name: 'topp 상세' })).toHaveCount(0);
  // 이름을 누르면 상세 창이 열린다.
  await page.getByRole('main').getByRole('button', { name: 'topp', exact: true }).click();
  await expect(page.getByRole('complementary', { name: 'topp 상세' })).toBeVisible();
});

test('연결 표시 없이 연 주소(즐겨찾기 · 직접 입력)는 확인 화면 없이 지금 연결로 열린다', async ({ page }) => {
  await login(page);
  await chooseConnection(page);
  await page.goto('/admin/catalog/workspaces?name=topp');
  await expect(page).toHaveURL(/__connectionVersion=[0-9a-f]{8,}/);
  await expect(page.getByText('연결 설정 확인이 필요합니다.')).toHaveCount(0);
  await expect(page.locator('tr[data-row="topp"]')).toBeVisible();
  // 판 값이 빈 채로 저장된 탭 주소도 같다.
  await page.goto(page.url().replace(/__connectionVersion=[^&]*/, '__connectionVersion='));
  await expect(page).toHaveURL(/__connectionVersion=[0-9a-f]{8,}/);
  await expect(page.locator('tr[data-row="topp"]')).toBeVisible();
});

test('트리 메뉴로 워크스페이스 설정을 복사해 다른 워크스페이스에 붙여넣는다(미리 보기 → 적용, 모의 서버에만)', async ({ page }) => {
  await login(page);
  await chooseConnection(page);
  const tree = page.getByRole('tree', { name: '연결 트리' });
  await tree.locator('[data-node][data-tree-label="워크스페이스"]').click({ button: 'right' });
  await page.getByRole('menuitem', { name: '펼치기' }).click();
  await tree.locator('[data-node][data-tree-label="topp"]').click({ button: 'right' });
  await expect(page.getByRole('menuitem', { name: '설정 내보내기(파일)…' })).toBeVisible();
  await page.getByRole('menuitem', { name: '설정 복사' }).click();
  await expect(tree.getByRole('status')).toContainText('복사했습니다');

  await tree.locator('[data-node][data-tree-label="sf"]').click({ button: 'right' });
  await page.getByRole('menuitem', { name: '설정 붙여넣기…' }).click();
  const dialog = page.getByRole('dialog', { name: /설정 가져오기/ });
  await expect(dialog).toContainText('topp 의 것을 sf 에 붙여넣습니다');
  // 모의 서버는 카탈로그는 무엇이든 있다고 답한다 — 건너뛰기면 sf 로 바뀐 접근 규칙(sf.*.r)만 새로 만들고,
  // 덮어쓰기면 스타일 · 레이어도 바꾼다.
  await expect(dialog.getByText(/만들기 \d+ · 바꾸기 \d+ · 건너뜀 \d+ · 막힘 \d+/)).toBeVisible();
  await expect(dialog.getByRole('button', { name: '1개 가져오기' })).toBeEnabled();
  await expect(dialog.locator('li').filter({ hasText: 'sf.*.r' })).toContainText('만들기');
  await dialog.getByLabel('덮어쓰기').check();
  const apply = dialog.getByRole('button', { name: /^[1-9]\d*개 가져오기$/ });
  await expect(apply).toBeEnabled();
  await expect(dialog.getByText('sf:styles-1')).toBeVisible();
  await apply.click();
  await expect(dialog).toContainText('모두 했습니다');
  // 적용하며 스냅샷을 남겼다 — 바로 되돌리고, 연결의 가져오기 기록에서도 본다.
  await dialog.getByRole('button', { name: '되돌리기…' }).click();
  await dialog.getByRole('button', { name: '정말 되돌리기' }).click();
  await expect(dialog.getByRole('region', { name: '되돌리기 결과' })).toContainText(/되돌렸습니다|되돌렸고/);
  await dialog.getByRole('button', { name: '닫기' }).last().click();
  await expect(dialog).toHaveCount(0);
  await tree.locator('[data-server]').first().click({ button: 'right' });
  await page.getByRole('menuitem', { name: '가져오기 기록…' }).click();
  const history = page.getByRole('dialog', { name: /가져오기 기록/ });
  await expect(history.getByRole('list', { name: '가져오기 기록' }).locator('li').first()).toContainText('되돌림');
  await history.getByRole('button', { name: '그 뒤로 달라진 것' }).first().click();
  await expect(history).toContainText(/바꾼 것 \d+개 가운데/);
});

test('서버 비교의 설정 차이 — 같은 모의 서버 두 연결은 옮길 차이가 없다', async ({ page }) => {
  await login(page);
  await chooseConnection(page);
  // 같은 모의 GeoServer 를 가리키는 두 번째 연결(이 시험 서버의 임시 연결 파일에만).
  const created = await page.request.post('/api/servers', {
    headers: { origin: new URL(page.url()).origin },
    data: { name: '비교용 GeoServer', kind: 'geoserver', baseUrl: `http://127.0.0.1:${MOCK_PORT}/geoserver`, authMode: 'basic', username: 'admin', secret: 'geoserver' },
  });
  expect(created.status()).toBe(201);
  await open(page, '/admin/servers/compare');
  const section = page.locator('section[aria-labelledby="catalog-diff"]');
  await section.getByRole('combobox', { name: '대상' }).selectOption({ label: '비교용 GeoServer' });
  await section.getByLabel('범위(워크스페이스, 비우면 서버 전체)').fill('topp');
  await section.getByRole('button', { name: '차이 보기' }).click();
  await expect(section.getByText(/원본에만 0 · 다름 0 · 같음 \d+ · 대상에만 0/)).toBeVisible();
  await expect(section.getByText('옮길 차이가 없습니다.')).toBeVisible();
  await section.getByLabel('같은 것 · 대상에만 있는 것도 보기').check();
  await expect(section.getByRole('region', { name: '설정 차이' }).getByText('topp:layers-1')).toBeVisible();
  await expect(section.getByRole('button', { name: '고른 0개 옮기기…' })).toBeDisabled();
});

test('전역 레이어 그룹은 트리 · 카탈로그 화면에서 보이고 구성원(여러 워크스페이스)을 펼친다', async ({ page }) => {
  await login(page);
  await chooseConnection(page);
  const tree = page.getByRole('tree', { name: '연결 트리' });
  await tree.locator('[data-node][data-tree-label="전역 레이어 그룹"]').click({ button: 'right' });
  await page.getByRole('menuitem', { name: '펼치기' }).click();
  await tree.locator('[data-node][data-tree-label="overview"]').click({ button: 'right' });
  await page.getByRole('menuitem', { name: '펼치기' }).click();
  await expect(tree.locator('[data-node][data-tree-label="topp:layers-1"]')).toBeVisible();
  await expect(tree.locator('[data-node][data-tree-label="sf:layers-2"]')).toBeVisible();
  await open(page, '/admin/catalog/global-layer-groups');
  await expect(page.getByRole('main').getByRole('button', { name: 'overview', exact: true })).toBeVisible();
});

test('보안 화면은 데이터 접근 규칙을 보이고 더한다(모의 서버에만)', async ({ page }) => {
  await login(page);
  await chooseConnection(page);
  await open(page, '/admin/system/security');
  const section = page.locator('section[aria-labelledby="layer-rules"]');
  const table = section.getByRole('region', { name: '데이터 접근 규칙' });
  await expect(table.getByText('topp.*.r')).toBeVisible();
  await expect(table.getByText('ROLE_AUTHENTICATED')).toBeVisible();
  await section.getByLabel('워크스페이스').fill('sf');
  await section.getByLabel('레이어').fill('roads');
  await section.getByLabel('역할(쉼표로, 모두는 *)').fill('ROLE_ANALYST');
  await expect(section.getByText('만들 규칙: sf.roads.r')).toBeVisible();
  await section.getByRole('button', { name: '규칙 더하기' }).click();
  await expect(section.getByRole('status')).toContainText('sf.roads.r');
});

test('직접 고친 레이어도 가져오기 기록에 남고 되돌린다(모의 서버에만)', async ({ page }) => {
  await login(page);
  await chooseTasteGeo(page, '기록용 TASTEGEO');
  await open(page, '/admin/catalog/layers?workspace=topp');
  await page.getByRole('main').getByRole('button', { name: 'layers-1', exact: true }).click();
  await page.getByRole('button', { name: '수정', exact: true }).click();
  const form = page.getByRole('dialog');
  await form.getByLabel('기본 스타일').fill('polygon');
  await form.getByRole('button', { name: '저장', exact: true }).click();
  await expect(page.getByText('레이어을(를) 저장했습니다.')).toBeVisible();

  const tree = page.getByRole('tree', { name: '연결 트리' });
  await tree.locator('[data-server][data-tree-label="기록용 TASTEGEO"]').click({ button: 'right' });
  await page.getByRole('menuitem', { name: '가져오기 기록…' }).click();
  const history = page.getByRole('dialog', { name: /가져오기 기록/ });
  const entry = history.getByRole('list', { name: '가져오기 기록' }).locator('li').filter({ hasText: '직접 고침' }).first();
  await expect(entry).toContainText('topp:layers-1');
  await entry.getByRole('button', { name: '되돌리기…' }).click();
  await entry.getByRole('button', { name: '정말 되돌리기' }).click();
  await expect(entry).toContainText(/되돌렸습니다/);
});

test('보안 화면은 사용자 · 그룹 · 역할을 보이고 사용자를 만든다(모의 서버에만)', async ({ page }) => {
  await login(page);
  await chooseConnection(page);
  await open(page, '/admin/system/security');
  const section = page.locator('section[aria-labelledby="security-directory"]');
  const users = section.getByRole('region', { name: '사용자' });
  await expect(users.getByText('admin', { exact: true })).toBeVisible();
  await expect(users.getByText('ADMIN', { exact: true })).toBeVisible();
  await expect(section.getByRole('list', { name: '그룹' })).toContainText('ROLE_ANALYST');
  await section.getByLabel('사용자 이름').fill('kim');
  await section.getByLabel('비밀번호(8자 이상)').fill('kim-password-1');
  await section.getByRole('button', { name: '사용자 만들기' }).click();
  await expect(section.getByRole('status')).toContainText('kim');
  // 인증 키(?authkey=)는 TASTEGEO 서버에만 있다 — GeoServer 연결에는 열이 없다.
  await expect(users.getByRole('button', { name: '발급' })).toHaveCount(0);
});

test('탭이 넘쳐 밀리면 끝에 열린 탭 목록(▾)이 나타난다', async ({ page }) => {
  await page.setViewportSize({ width: 1000, height: 800 });
  await login(page);
  await chooseConnection(page);
  await open(page, '/admin/dashboard');
  await expect(page.getByRole('tablist')).toBeVisible();
  await expect(page.getByRole('button', { name: /열린 탭 \d+개 목록/ })).toHaveCount(0);
  // 화면마다 새 탭 — 띠가 넘칠 만큼 연다.
  for (const path of ['/admin/catalog/workspaces', '/admin/catalog/styles', '/admin/catalog/layer-groups', '/admin/services/wms', '/admin/services/wfs', '/admin/services/wmts', '/admin/services/wcs', '/admin/system/status', '/admin/system/settings', '/admin/system/logs', '/admin/servers']) {
    await open(page, path);
  }
  const list = page.getByRole('button', { name: /열린 탭 \d+개 목록/ });
  await expect(list).toBeVisible();
  await list.click();
  await expect(page.getByRole('menu').getByRole('menuitem', { name: /대시보드/ })).toBeVisible();
});

test('레이어 상세에서 형식을 골라 피처를 내려받는다', async ({ page }) => {
  await login(page);
  await chooseConnection(page);
  await open(page, '/admin/catalog/layers/view?workspace=topp&name=layers-1');
  const link = page.getByRole('link', { name: '내려받기' });
  await expect(link).toHaveAttribute('href', /format=shape-zip/);
  // 수화가 끝나기 전에 고른 값은 다시 그릴 때 되돌아갈 수 있다 — 고른 값이 들 때까지 다시 고른다.
  await expect(async () => {
    await page.getByLabel('내려받을 형식').selectOption('geopackage');
    await expect(link).toHaveAttribute('href', '/api/tastegeo/features/download?layer=topp%3Alayers-1&format=geopackage', { timeout: 1000 });
  }).toPass();
  const response = await page.request.get('/api/tastegeo/features/download?layer=topp%3Alayers-1&format=kml');
  expect(response.headers()['content-disposition']).toBe("attachment; filename*=UTF-8''layers-1.kml");
  expect((await page.request.get('/api/tastegeo/features/download?layer=topp%3Alayers-1&format=exe')).status()).toBe(400);
});

test('레이어 상세 지도에서 피처를 골라 속성을 고치고 Transaction 으로 저장한다', async ({ page }) => {
  await login(page);
  await chooseTasteGeo(page, '편집용 TASTEGEO');
  await open(page, '/admin/catalog/layers/view?workspace=topp&name=layers-1');
  await expect(async () => {
    await page.getByRole('button', { name: '피처 편집' }).click();
    await expect(page.getByRole('button', { name: '편집 끝내기' })).toBeVisible({ timeout: 1000 });
  }).toPass();
  await expect(page.getByText('지도 범위의 피처 2개')).toBeVisible();
  // 지도 가운데를 지나는 강변북로를 누른다.
  const map = page.getByLabel('topp:layers-1 지도');
  await expect(async () => {
    await map.click({ timeout: 3000 });
    await expect(page.getByRole('heading', { name: '피처 layers-1.1' })).toBeVisible({ timeout: 1000 });
  }).toPass();
  const name = page.getByLabel(/^name/);
  await expect(name).toHaveValue('강변북로');
  await name.fill('강변북로 <새 이름>');
  await page.getByLabel(/^lanes/).fill('넷');
  await page.getByRole('button', { name: '속성 적용' }).click();
  await expect(page.getByRole('region', { name: '지도' }).getByRole('alert')).toContainText('lanes 은(는) 정수입니다.');
  await page.getByLabel(/^lanes/).fill('5');
  await page.getByRole('button', { name: '속성 적용' }).click();
  const pending = page.getByRole('list', { name: '저장 대기 목록' });
  await expect(pending).toContainText('수정');
  await expect(pending).toContainText('layers-1.1');
  await page.getByRole('button', { name: '피처 삭제' }).click();
  await expect(pending).toContainText('삭제');
  await page.getByRole('button', { name: '되돌리기' }).click();
  await expect(pending).toContainText('수정');
  await page.getByRole('button', { name: '저장', exact: true }).click();
  await expect(page.getByText('저장했습니다 — 추가 0, 수정 1, 삭제 0')).toBeVisible();
  await expect(page.getByText('아직 바꾼 것이 없습니다.')).toBeVisible();
  // 저장 API 는 레이어 이름과 변경을 검사한다.
  expect(await page.evaluate(async () => (await fetch('/api/tastegeo/features/transaction', { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ layer: 'nope', changes: [] }) })).status)).toBe(400);
});

test('피처 타입 양식에서 SQL 뷰를 저장 전에 미리 실행한다', async ({ page }) => {
  await login(page);
  await chooseConnection(page);
  await open(page, '/admin/catalog/feature-types?workspace=topp');
  await page.getByRole('textbox', { name: '데이터스토어' }).fill('pg');
  await page.getByRole('button', { name: '피처 타입 등록' }).click();
  const dialog = page.getByRole('dialog');
  await expect(dialog.getByRole('button', { name: 'SQL 미리 실행' })).toHaveCount(0);
  await dialog.getByLabel('SQL 뷰 이름').fill('cities_view');
  await dialog.getByLabel('SQL 뷰 질의').fill('select name, geom from cities');
  await dialog.getByRole('button', { name: 'SQL 미리 실행' }).click();
  const table = dialog.getByRole('table', { name: 'SQL 미리 실행 결과' });
  await expect(table).toContainText('Seoul');
  await expect(table).toContainText('geometry');
  await dialog.getByLabel('SQL 뷰 질의').fill('select missing from cities');
  await dialog.getByRole('button', { name: 'SQL 미리 실행' }).click();
  await expect(dialog.getByRole('alert').filter({ hasText: 'column' })).toContainText('column "missing" does not exist');
  // 긴 양식도 창 안에서 내려 저장 단추까지 닿는다.
  await dialog.getByRole('button', { name: '저장', exact: true }).scrollIntoViewIfNeeded();
  await expect(dialog.getByRole('button', { name: '저장', exact: true })).toBeInViewport();
});

test('OGC API 화면은 주소 · 컬렉션 · 스타일을 보이고 피처를 시험으로 받는다', async ({ page }) => {
  await login(page);
  await chooseConnection(page);
  await open(page, '/admin/services/ogc');
  await expect(page.getByRole('link', { name: 'http://mock/ogc/tiles/v1' })).toBeVisible();
  const table = page.getByRole('region', { name: 'OGC API 컬렉션' });
  await expect(table).toContainText('USA Population');
  await expect(table).toContainText('http://mock/ogc/tiles/v1/collections/topp:states/tiles/WebMercatorQuad/{tileMatrix}/{tileRow}/{tileCol}?f=mvt');
  await page.getByRole('button', { name: 'topp:states 피처 5개 받기' }).click();
  await expect(page.getByText('Illinois')).toBeVisible();
  await expect(page.getByRole('link', { name: 'population' })).toHaveAttribute('href', 'http://mock/ogc/styles/v1/styles/population?f=sld10');
});

test('CSW 화면은 주소와 레코드를 보이고 검색한다', async ({ page }) => {
  await login(page);
  await chooseConnection(page);
  await open(page, '/admin/services/csw');
  await expect(page.getByText('http://mock/csw')).toBeVisible();
  const table = page.getByRole('region', { name: 'CSW 레코드' });
  await expect(table).toContainText('제목 topp:states');
  await page.getByRole('searchbox', { name: '레코드 검색' }).fill('roads');
  await page.getByRole('button', { name: '검색', exact: true }).click();
  await expect(table).not.toContainText('topp:states');
  await expect(table.getByRole('link', { name: 'OGC:WMS' })).toHaveAttribute('href', 'http://mock/wms');
});

test('데이터 올리기는 파일 종류에 맞는 REST 로 보내고 만든 레이어를 보인다', async ({ page }) => {
  await login(page);
  await chooseConnection(page);
  await open(page, '/admin/catalog/upload');
  await page.getByLabel('올릴 파일').setInputFiles({ name: 'seoul roads.zip', mimeType: 'application/zip', buffer: Buffer.from('PK fake zip') });
  await expect(page.getByLabel('저장소 이름')).toHaveValue('seoul_roads');
  await page.getByRole('button', { name: '올리기' }).click();
  await expect(page.getByRole('status')).toContainText('seoul_roads');
  await expect(page.getByRole('link', { name: /:roads$/ })).toBeVisible();
  await page.getByLabel('올릴 파일').setInputFiles({ name: '도로 중심선.zip', mimeType: 'application/zip', buffer: Buffer.from('PK fake zip') });
  await expect(page.getByLabel('저장소 이름')).toHaveValue('도로_중심선');
  await page.getByRole('button', { name: '올리기' }).click();
  await expect(page.getByRole('status')).toContainText('도로_중심선');
  await page.getByLabel('올릴 파일').setInputFiles({ name: 'notes.txt', mimeType: 'text/plain', buffer: Buffer.from('x') });
  await expect(page.getByText('.zip(Shapefile) · .gpkg · .parquet · .tif 파일만 올릴 수 있습니다.')).toBeVisible();
  await expect(page.getByRole('button', { name: '올리기' })).toBeDisabled();
});

test('탭 오른쪽 클릭 메뉴로 오른쪽 · 다른 탭을 닫는다', async ({ page }) => {
  await login(page);
  await chooseConnection(page);
  const tabs = page.getByRole('tablist').getByRole('tab');
  // 탭이 저장된 뒤에 다음 화면을 연다.
  for (const [index, path] of ['/admin/dashboard', '/admin/catalog/workspaces', '/admin/catalog/styles', '/admin/catalog/layer-groups'].entries()) {
    await open(page, path);
    await expect(tabs).toHaveCount(index + 1);
  }
  await tabs.nth(1).click({ button: 'right' });
  const menu = page.getByRole('menu');
  await menu.getByRole('menuitem', { name: /오른쪽 탭 닫기/ }).click();
  await expect(tabs).toHaveCount(2);
  // 지금 탭(레이어 그룹)이 닫혔으므로 메뉴를 연 탭으로 간다.
  await expect(page).toHaveURL(/\/admin\/catalog\/workspaces/);
  await tabs.nth(1).press('Shift+F10');
  await expect(menu.getByRole('menuitem', { name: /오른쪽 탭 닫기/ })).toBeDisabled();
  await menu.getByRole('menuitem', { name: /다른 탭 닫기/ }).click();
  await expect(tabs).toHaveCount(1);
  await expect(page.getByRole('menu')).toHaveCount(0);
});

test('시간이 있는 레이어는 지도 위에서 시간을 고르고, 지도 요청에 TIME 이 실린다', async ({ page }) => {
  await login(page);
  await chooseConnection(page);
  const first = page.waitForRequest((request) => request.url().includes('/api/tastegeo/map') && request.url().includes('TIME=2026-10-02'));
  await open(page, '/admin/catalog/layers/view?workspace=topp&name=layers-1');
  await first;
  const time = page.getByLabel('시간 고르기');
  await expect(time).toHaveValue('2026-10-02T00:00:00.000Z');
  const older = page.waitForRequest((request) => request.url().includes('/api/tastegeo/map') && request.url().includes('TIME=2026-10-01'));
  await time.selectOption('2026-10-01T00:00:00.000Z');
  await older;
});

test('탭을 오가도 화면에서 고른 값이 그대로 남는다(지도 미리보기)', async ({ page }) => {
  await login(page);
  await chooseConnection(page);
  await open(page, '/admin/dashboard');
  await open(page, '/admin/map-preview');
  const workspace = page.getByRole('combobox', { name: '워크스페이스', exact: true });
  const layer = page.getByRole('combobox', { name: '레이어', exact: true });
  await expect(workspace).toHaveValue('topp');
  await workspace.selectOption('sf');
  await expect(layer).toHaveValue('layers-1');
  await layer.selectOption('layers-2');
  const tabs = page.getByRole('tablist').getByRole('tab');
  await tabs.nth(0).click();
  await expect(page).toHaveURL(/\/admin\/dashboard/);
  await tabs.nth(1).click();
  await expect(page).toHaveURL(/\/admin\/map-preview/);
  // 돌아온 바로 그때도 고른 레이어가 칸에 있고, 「고르세요」 안내가 잠깐도 보이지 않는다.
  for (let check = 0; check < 10; check += 1) {
    expect(await page.getByText('미리 볼 레이어를 고르세요').isVisible()).toBe(false);
    await page.waitForTimeout(50);
  }
  await expect(workspace).toHaveValue('sf');
  await expect(layer).toHaveValue('layers-2');
  // 새로 고쳐도(이 브라우저 탭 안에서는) 남는다.
  await page.reload();
  await expect(workspace).toHaveValue('sf');
  await expect(layer).toHaveValue('layers-2');
});

test('스타일 편집기에서 속성을 계급으로 나눠 주제도 SLD 를 만든다', async ({ page }) => {
  await login(page);
  await chooseConnection(page);
  await open(page, '/admin/catalog/styles/edit?name=point');
  const code = page.getByLabel('SLD 코드');
  await expect(code).toHaveValue(/StyledLayerDescriptor/);
  await page.getByRole('button', { name: '주제도 만들기' }).click();
  const attribute = page.getByRole('combobox', { name: /속성/ });
  await expect(attribute).toHaveValue('lanes');
  await page.getByRole('combobox', { name: '나누는 방법' }).selectOption('jenks');
  await page.getByRole('button', { name: '분류하기' }).click();
  const classes = page.getByRole('list', { name: '계급' }).getByRole('listitem');
  await expect(classes).toHaveCount(2);
  await expect(classes.first()).toContainText('4 – 5');
  await page.getByRole('button', { name: '편집기에 넣기' }).click();
  await expect(code).toHaveValue(/class-2/);
});

test('데이터 추출은 백그라운드로 gs:Download 를 돌리고 파일을 내려받게 한다', async ({ page }) => {
  await login(page);
  await chooseConnection(page);
  await open(page, '/admin/catalog/extract');
  await expect(page.getByRole('combobox', { name: '레이어', exact: true })).toHaveValue('layers-1');
  await page.getByRole('combobox', { name: '파일 형식' }).selectOption('shape-zip');
  await page.getByRole('button', { name: '추출하기' }).click();
  const link = page.getByRole('link', { name: '내려받기' });
  await expect(link).toHaveAttribute('href', '/api/tastegeo/extract/ex-1');
  const response = await page.request.get('/api/tastegeo/extract/ex-1');
  expect(response.headers()['content-disposition']).toBe('attachment; filename=layers-1.zip');
});

test('TASTEGEO 연결의 지도 미리보기에서 축척을 골라 PDF 로 인쇄한다', async ({ page }) => {
  await login(page);
  await chooseTasteGeo(page, '인쇄용 TASTEGEO');
  await open(page, '/admin/map-preview');
  await expect(page.getByRole('combobox', { name: '레이어', exact: true })).toHaveValue('layers-1');
  await page.getByRole('button', { name: '인쇄', exact: true }).click();
  await expect(page.getByRole('img', { name: '인쇄 범위' })).toBeVisible();
  await page.getByRole('combobox', { name: '축척' }).selectOption({ label: '1:25,000' });
  await page.getByLabel('제목', { exact: true }).fill('도로망');
  const sent = page.waitForRequest((request) => request.url().endsWith('/api/tastegeo/print'));
  const download = page.waitForEvent('download');
  await page.getByRole('button', { name: 'PDF 만들기' }).click();
  expect((await sent).postDataJSON()).toMatchObject({ layers: ['topp:layers-1'], scale: 25000, title: '도로망', paper: 'A4', orientation: 'landscape' });
  expect((await download).suggestedFilename()).toBe('도로망.pdf');
  await expect(page.getByText(/PDF 를 만들었습니다 — 1:25,000/)).toBeVisible();
});

test('GeoServer 전환 마법사 — 점검하고 파일과 설정을 옮긴 뒤 레이어를 확인한다', async ({ page }) => {
  await login(page);
  await chooseConnection(page);
  const created = await page.request.post('/api/servers', {
    headers: { origin: new URL(page.url()).origin },
    data: { name: '전환 대상 TASTEGEO', kind: 'tastegeo', baseUrl: `http://127.0.0.1:${MOCK_PORT}/target/geoserver`, authMode: 'basic', username: 'admin', secret: 'geoserver' },
  });
  expect(created.status()).toBe(201);
  await open(page, '/admin/servers/migration');
  await expect(page.getByRole('heading', { name: 'GeoServer 전환', level: 1 })).toBeVisible();
  await page.getByRole('combobox', { name: '원본 GeoServer' }).selectOption({ label: '시험 GeoServer' });
  await page.getByRole('combobox', { name: '대상 TASTEGEO' }).selectOption({ label: '전환 대상 TASTEGEO' });
  await page.getByLabel('범위(워크스페이스, 비우면 서버 전체)').fill('migrate');
  await page.getByRole('button', { name: '점검 시작' }).click();
  await expect(page.getByText(/옮길 설정은 \d+개입니다/)).toBeVisible();
  await page.getByRole('button', { name: '다음' }).click();

  const stores = page.getByRole('region', { name: '데이터 저장소' });
  await expect(stores.getByText('vectors/roads/roads.shp')).toBeVisible();
  await page.getByRole('button', { name: '고른 1개 옮기기' }).click();
  await expect(stores.getByText('옮겼습니다.')).toBeVisible();
  await page.getByRole('button', { name: '다음' }).click();

  await page.getByRole('button', { name: '옮길 설정 확인…' }).click();
  const dialog = page.getByRole('dialog');
  await dialog.getByRole('button', { name: /개 가져오기$/ }).click();
  await expect(dialog.getByText(/개 모두 했습니다/)).toBeVisible();
  await dialog.getByRole('button', { name: '닫기' }).first().click();

  if (!(await page.getByRole('button', { name: '레이어 1개 확인' }).isVisible())) await page.getByRole('button', { name: '다음' }).click();
  await page.getByRole('button', { name: '레이어 1개 확인' }).click();
  await expect(page.getByText('모든 레이어가 같습니다')).toBeVisible();
  await expect(page.getByText('3 → 3')).toBeVisible();
});

test('GeoServer 연결 · 워크스페이스 · 저장소를 TASTEGEO 연결에 끌어 놓으면 그 범위로 전환 마법사가 열린다', async ({ page }) => {
  await login(page);
  await chooseConnection(page);
  const created = await page.request.post('/api/servers', {
    headers: { origin: new URL(page.url()).origin },
    data: { name: '끌어 놓기 대상 TASTEGEO', kind: 'tastegeo', baseUrl: `http://127.0.0.1:${MOCK_PORT}/target/geoserver`, authMode: 'basic', username: 'admin', secret: 'geoserver' },
  });
  expect(created.status()).toBe(201);
  await page.reload();
  const tree = page.getByRole('tree', { name: '연결 트리' });
  await tree.locator('[data-node][data-tree-label="워크스페이스"]').first().click({ button: 'right' });
  await page.getByRole('menuitem', { name: '펼치기' }).click();
  await tree.locator('[data-node][data-tree-label="topp"]').first().dragTo(tree.locator('[data-server][data-tree-label="끌어 놓기 대상 TASTEGEO"]'));
  await expect(page).toHaveURL(/\/admin\/servers\/migration\?/);
  await expect(page.getByRole('combobox', { name: '원본 GeoServer' })).toHaveValue(/.+/);
  await expect(page.getByRole('combobox', { name: '대상 TASTEGEO' }).locator('option:checked')).toHaveText('끌어 놓기 대상 TASTEGEO');
  await expect(page.getByLabel('범위(워크스페이스, 비우면 서버 전체)')).toHaveValue('topp');

  // 연결 줄을 끌면 서버 전체.
  await tree.locator('[data-server][data-tree-label="시험 GeoServer"]').dragTo(tree.locator('[data-server][data-tree-label="끌어 놓기 대상 TASTEGEO"]'));
  await expect(page).toHaveURL(/\/admin\/servers\/migration\?/);
  await expect(page.getByLabel('범위(워크스페이스, 비우면 서버 전체)')).toHaveValue('');

  // 저장소처럼 좁은 마디는 트리 경로로 와서 그 범위만 점검한다.
  await open(page, '/admin/servers/migration?path=' + encodeURIComponent('workspaces/migrate/datastores/roads'));
  await page.getByRole('combobox', { name: '원본 GeoServer' }).selectOption({ label: '시험 GeoServer' });
  await expect(page.getByTestId('migration-scope')).toHaveText('migrate:roads');
  await page.getByRole('button', { name: '점검 시작' }).click();
  await expect(page.getByText(/옮길 설정은 \d+개입니다/)).toBeVisible();
  await page.getByRole('button', { name: '이전' }).click();
  await page.getByRole('button', { name: '범위 지우기' }).click();
  await expect(page.getByLabel('범위(워크스페이스, 비우면 서버 전체)')).toBeVisible();
});

test('요청 제한 화면은 규칙을 양식으로 더하고, 틀린 줄을 알려 주며 저장한다(모의 서버에만)', async ({ page }) => {
  await login(page);
  await chooseTasteGeo(page, '제한용 TASTEGEO');
  await open(page, '/admin/system/control-flow');
  const status = page.getByRole('region', { name: '규칙별 현황' }).last();
  await expect(status.getByRole('row').filter({ hasText: 'ows.global' })).toContainText('100');
  await page.getByLabel('요청(비우면 모두)').fill('GetMap');
  await page.getByLabel('동시 요청 수').fill('8');
  await page.getByRole('button', { name: '규칙 추가' }).click();
  const text = page.getByRole('textbox', { name: '규칙 본문' });
  await expect(text).toHaveValue('ows.global=100\nows.wms.getmap=8\n');
  await text.fill('ows.global=100\nows.wms.getmap=fast\n');
  await page.getByRole('button', { name: '저장하고 적용' }).click();
  await expect(page.getByRole('list', { name: '규칙 문제' })).toContainText('2번째 줄');
  await text.fill('ows.global=100\nows.wms.getmap=8\n');
  await page.getByRole('button', { name: '저장하고 적용' }).click();
  await expect(page.getByText('요청 제한을 저장하고 적용했습니다.')).toBeVisible();
  await expect(status.getByRole('row').filter({ hasText: 'ows.wms.getmap' })).toContainText('8');

  // 백업에 들어간 규칙이 복원 때 돌아온다.
  await open(page, '/admin/system/backup');
  let backup = '';
  // 화면이 준비되기 전에 누르면 아무 일도 없으므로 다시 누른다.
  await expect(async () => {
    const downloading = page.waitForEvent('download', { timeout: 3_000 });
    await page.getByRole('button', { name: '백업 내려받기' }).click();
    backup = await (await downloading).path();
  }).toPass();
  await open(page, '/admin/system/control-flow');
  await text.fill('ows.global=5\n');
  await page.getByRole('button', { name: '저장하고 적용' }).click();
  await expect(page.getByText('요청 제한을 저장하고 적용했습니다.')).toBeVisible();
  await open(page, '/admin/system/backup');
  await page.locator('input[type=file]').setInputFiles(backup);
  await page.getByRole('button', { name: '서버에서 검사' }).click();
  await page.getByRole('button', { name: '복원', exact: true }).click();
  const confirm = page.getByRole('alertdialog');
  await confirm.getByRole('textbox').fill('RESTORE');
  await confirm.getByRole('button', { name: '복원' }).click();
  await expect(page.getByText(/복원했습니다 — .*요청 제한/)).toBeVisible();
  await open(page, '/admin/system/control-flow');
  await expect(text).toHaveValue('ows.global=100\nows.wms.getmap=8\n');
});

test('전역 설정 화면에서 담당자 정보를 저장하면 다시 열어도 남아 있다(모의 서버에만)', async ({ page }) => {
  await login(page);
  await chooseConnection(page);
  await open(page, '/admin/system/settings');
  const organization = page.getByLabel('기관', { exact: true });
  await expect(organization).toHaveValue('이전 기관');
  await organization.fill('지도 & 자료과');
  await page.getByLabel('이메일', { exact: true }).fill('map@example.com');
  await page.getByRole('button', { name: '저장', exact: true }).click();
  await expect(page.getByText('담당자 정보를 저장했습니다.')).toBeVisible();
  await page.reload();
  await expect(organization).toHaveValue('지도 & 자료과');
  await expect(page.getByLabel('이메일', { exact: true })).toHaveValue('map@example.com');
});
