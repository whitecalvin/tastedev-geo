import type { Metadata } from 'next';
import { StoreWizard } from '@/components/store-wizard';
export default function Page() { return <StoreWizard />; }

export const metadata: Metadata = { title: '저장소 마법사' };
