import {
  createCipheriv,
  createDecipheriv,
  createHash,
  pbkdf2 as pbkdf2Callback,
  randomBytes,
  timingSafeEqual,
} from 'node:crypto';
import { promisify } from 'node:util';

const pbkdf2 = promisify(pbkdf2Callback);
const PASSWORD_SCHEME = 'pbkdf2-sha256';
const PASSWORD_ITERATIONS = 310_000;
const PASSWORD_KEY_LENGTH = 32;
const SESSION_VERSION = 'v1';
const SESSION_ALGORITHM = 'aes-256-gcm';

export type AdminSessionPayload = {
  userId: string;
  username: string;
  displayName: string;
  issuedAt: number;
  expiresAt: number;
  /** 세션을 만들 때의 비밀번호 표(credentialTag). 비밀번호가 바뀌면 맞지 않아 그 세션은 끝난다. */
  credential?: string;
  /** 운영자 역할(lib/auth/roles.ts). 없으면 주 관리자 세션(이 기능 전에 받은 세션). 실제 역할은 요청마다 계정 파일에서 다시 읽는다. */
  role?: string;
  /** Issuer/client binding; absent legacy SSO sessions must authenticate again. */
  ssoBinding?: string;
};

export async function hashPassword(
  password: string,
  iterations = PASSWORD_ITERATIONS,
): Promise<string> {
  if (password.length < 12 || password.length > 512) {
    throw new Error('Password must contain between 12 and 512 characters.');
  }
  const salt = randomBytes(16);
  const derived = await pbkdf2(password, salt, iterations, PASSWORD_KEY_LENGTH, 'sha256');
  return [PASSWORD_SCHEME, iterations, salt.toString('base64url'), derived.toString('base64url')].join('$');
}

/**
 * 해시의 칸 나눔 — `pbkdf2-sha256$반복$소금$해시`(설치본 · 화면에서 바꾼 것) 또는 같은 값을 `:` 로 나눈 꼴.
 * `:` 꼴은 개발용 .env 파일을 위한 것이다: Next.js 는 .env 파일의 `$이름` 을 다른 변수로 바꿔 치우고, 같은 이름이
 * 바깥 환경에 있어도 그 값까지 바꾼다. base64url 소금 · 해시에는 `:` 가 없으므로 두 꼴은 섞이지 않는다.
 */
export function passwordHashParts(encoded: string): string[] {
  const separator = encoded.startsWith(`${PASSWORD_SCHEME}:`) ? ':' : '$';
  return encoded.split(separator);
}

export async function verifyPassword(password: string, encoded: string): Promise<boolean> {
  const [scheme, rawIterations, rawSalt, rawExpected, ...rest] = passwordHashParts(encoded);
  const iterations = Number(rawIterations);
  if (
    scheme !== PASSWORD_SCHEME ||
    rest.length > 0 ||
    !Number.isInteger(iterations) ||
    iterations < 100_000 ||
    iterations > 1_000_000 ||
    !rawSalt ||
    !rawExpected
  ) {
    return false;
  }

  try {
    const salt = Buffer.from(rawSalt, 'base64url');
    const expected = Buffer.from(rawExpected, 'base64url');
    if (salt.length < 16 || expected.length !== PASSWORD_KEY_LENGTH) return false;
    const actual = await pbkdf2(password, salt, iterations, expected.length, 'sha256');
    return timingSafeEqual(actual, expected);
  } catch {
    return false;
  }
}

export function secureStringEqual(left: string, right: string): boolean {
  const leftDigest = createHash('sha256').update(left, 'utf8').digest();
  const rightDigest = createHash('sha256').update(right, 'utf8').digest();
  return timingSafeEqual(leftDigest, rightDigest);
}

export function encryptSession(payload: AdminSessionPayload, secret: string): string {
  const iv = randomBytes(12);
  const cipher = createCipheriv(SESSION_ALGORITHM, sessionKey(secret), iv);
  const ciphertext = Buffer.concat([
    cipher.update(JSON.stringify(payload), 'utf8'),
    cipher.final(),
  ]);
  const tag = cipher.getAuthTag();
  return [SESSION_VERSION, iv.toString('base64url'), ciphertext.toString('base64url'), tag.toString('base64url')].join('.');
}

export function decryptSession(
  token: string,
  secret: string,
  now = Date.now(),
): AdminSessionPayload | null {
  const [version, rawIv, rawCiphertext, rawTag, ...rest] = token.split('.');
  if (version !== SESSION_VERSION || rest.length > 0 || !rawIv || !rawCiphertext || !rawTag) {
    return null;
  }

  try {
    const iv = Buffer.from(rawIv, 'base64url');
    const ciphertext = Buffer.from(rawCiphertext, 'base64url');
    const tag = Buffer.from(rawTag, 'base64url');
    if (iv.length !== 12 || tag.length !== 16 || ciphertext.length === 0) return null;
    const decipher = createDecipheriv(SESSION_ALGORITHM, sessionKey(secret), iv);
    decipher.setAuthTag(tag);
    const plaintext = Buffer.concat([decipher.update(ciphertext), decipher.final()]).toString('utf8');
    const value = JSON.parse(plaintext) as Partial<AdminSessionPayload>;
    if (
      typeof value.userId !== 'string' ||
      typeof value.username !== 'string' ||
      typeof value.displayName !== 'string' ||
      typeof value.issuedAt !== 'number' ||
      typeof value.expiresAt !== 'number' ||
      (value.credential !== undefined && typeof value.credential !== 'string') ||
      (value.role !== undefined && typeof value.role !== 'string') ||
      (value.ssoBinding !== undefined && typeof value.ssoBinding !== 'string') ||
      value.issuedAt > now ||
      value.expiresAt <= now
    ) {
      return null;
    }
    return value as AdminSessionPayload;
  } catch {
    return null;
  }
}

function sessionKey(secret: string): Buffer {
  if (secret.length < 32) throw new Error('Session secret must contain at least 32 characters.');
  return createHash('sha256').update(secret, 'utf8').digest();
}
