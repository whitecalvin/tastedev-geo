import { cpSync, existsSync, mkdirSync } from 'node:fs';
import { resolve } from 'node:path';

const projectRoot = resolve(import.meta.dirname, '..');
const standaloneRoot = resolve(projectRoot, '.next', 'standalone');

if (!existsSync(resolve(standaloneRoot, 'server.js'))) {
  throw new Error('Next.js standalone server was not generated. Check output: standalone in next.config.ts.');
}

mkdirSync(resolve(standaloneRoot, '.next'), { recursive: true });
cpSync(resolve(projectRoot, '.next', 'static'), resolve(standaloneRoot, '.next', 'static'), { recursive: true, force: true });
cpSync(resolve(projectRoot, 'public'), resolve(standaloneRoot, 'public'), { recursive: true, force: true });

console.log('Prepared .next/standalone with public and static assets.');
