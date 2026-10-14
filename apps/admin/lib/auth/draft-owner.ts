import { createHash } from 'node:crypto';

/** Stable across renewal, distinct across accounts and IdP issuers; contains no credentials. */
export function draftOwner(userId: string, issuer = ''): string {
  return createHash('sha256').update(JSON.stringify([userId, userId.startsWith('oidc:') ? issuer.trim() : 'local'])).digest('base64url');
}
