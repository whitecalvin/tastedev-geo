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
console.log(`pbkdf2-sha256$${iterations}$${salt.toString('base64url')}$${derived.toString('base64url')}`);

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
