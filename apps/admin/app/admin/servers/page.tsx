import type { Metadata } from 'next';
import { ServerManager } from '@/components/servers/server-manager';

export const metadata: Metadata = { title: '연결 관리' };

export default function ServersPage() {
  return <ServerManager />;
}
