import type { Metadata } from 'next';
import { SldEditor } from '@/components/sld-editor';
export default function Page() { return <SldEditor />; }

export const metadata: Metadata = { title: '스타일 편집기' };
