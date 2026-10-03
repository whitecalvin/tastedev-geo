import { pbkdf2 as pbkdf2Callback, randomBytes } from 'node:crypto';
import { promisify } from 'node:util';

const pbkdf2 = promisify(pbkdf2Callback);
const iterations = 310_000;
const password = await readPassword();

if (password.length < 12 || password.length > 512) {
  console.error('Password must contain between 12 and 512 characters.');
  process.exit(2);
}

const salt = randomBytes(16);
const derived = await pbkdf2(password, salt, iterations, 32, 'sha256');
const encoded = `pbkdf2-sha256$${iterations}$${salt.toString('base64url')}$${derived.toString('base64url')}`;
if (process.argv.includes('--env')) {
  // 개발용 .env.local 에 그대로 붙일 줄 — 같은 해시를 `:` 로 나눈 꼴. Next.js 는 .env 파일의 `$이름` 을 다른 변수로
  // 바꿔 치우고(따옴표로 감싸도), 같은 이름이 바깥 환경에 있으면 그 값까지 바꾸므로 `$` 없는 꼴을 쓴다.
  // 설치본의 admin.env(서비스가 읽음)는 `$` 꼴 그대로 둔다 — 두 꼴 모두 받는다(lib/auth/crypto.ts passwordHashParts).
  console.log(`TASTEGEO_ADMIN_PASSWORD_HASH=${encoded.replaceAll('$', ':')}`);
} else {
  console.log(encoded);
}

async function readPassword() {
  if (!process.stdin.isTTY) {
    let value = '';
    for await (const chunk of process.stdin) value += chunk;
    return value.replace(/[\r\n]+$/, '');
  }

  process.stdout.write('Admin password: ');
  process.stdin.setRawMode(true);
  process.stdin.resume();
  process.stdin.setEncoding('utf8');
  return new Promise((resolvePassword, reject) => {
    let value = '';
    const finish = () => {
      process.stdin.setRawMode(false);
      process.stdin.pause();
      process.stdout.write('\n');
      resolvePassword(value);
    };
    process.stdin.on('data', (key) => {
      if (key === '\u0003') {
        process.stdin.setRawMode(false);
        reject(new Error('Cancelled.'));
      } else if (key === '\r' || key === '\n') {
        finish();
      } else if (key === '\u007f' || key === '\b') {
        value = value.slice(0, -1);
      } else {
        value += key;
      }
    });
  });
}
