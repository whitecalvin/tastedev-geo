import type { NextConfig } from 'next';

const nextConfig: NextConfig = {
  // Emit a self-contained Node.js runtime for native Windows/Linux services.
  // The service package can run this with `node .next/standalone/server.js`
  // without carrying the development toolchain or the full source tree.
  output: 'standalone',
};

export default nextConfig;
