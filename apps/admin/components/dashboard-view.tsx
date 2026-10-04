'use client';

import { useState } from 'react';
import { RefreshCw } from 'lucide-react';
import type { DashboardSnapshot } from '@/lib/tastegeo/types';
import { PageHeader } from '@/components/ui/page-header';
import { Section } from '@/components/ui/section';
import { Ledger, StatTile } from '@/components/ui/stat-tile';
import { TableWrap, Th, Td } from '@/components/ui/table';
import { Field, FieldGrid } from '@/components/ui/field-grid';
import { Notice } from '@/components/ui/notice';
import { buttonClass } from '@/lib/ui';
import { StatusBadge } from './status-badge';
import { JsonViewer } from './json-viewer';
import { ServiceControl } from './service-control';
import { DEFAULT_SERVER_ID } from '@/lib/servers/kinds';

export function DashboardView({ initial }: { initial: DashboardSnapshot }) {
  const [snapshot, setSnapshot] = useState(initial);
  const [loading, setLoading] = useState(false);
  const refresh = async () => {
    setLoading(true);
    try { const response = await fetch('/api/tastegeo/status', { cache: 'no-store' }); const next = await response.json(); if (next?.state !== 'none') setSnapshot(next); }
    finally { setLoading(false); }
  };
  const counts = [
    ['워크스페이스', snapshot.counts.workspaces, '/admin/catalog/workspaces'],
    ['데이터스토어', snapshot.counts.datastores, '/admin/catalog/datastores'],
    ['레이어', snapshot.counts.layers, '/admin/catalog/layers'],
    ['스타일', snapshot.counts.styles, '/admin/catalog/styles'],
  ] as const;

  return (
    <div className="flex flex-col gap-8">
      <PageHeader
        title="대시보드"
        description="서버 상태, 카탈로그 구성과 OGC 서비스 준비 상태를 확인합니다."
        status={<StatusBadge state={snapshot.state} />}
        meta={[
          { label: '서버', value: `${snapshot.server.name} · ${snapshot.server.kind === 'geoserver' ? 'GeoServer' : 'TASTEGEO'}` },
          { label: '주소', value: snapshot.server.baseUrl },
          { label: '확인 시각', value: new Date(snapshot.checkedAt).toLocaleString('ko-KR') },
          { label: '버전', value: snapshot.version },
        ]}
      >
        <button type="button" onClick={() => void refresh()} disabled={loading} className={buttonClass}><RefreshCw size={14} className={loading ? 'animate-spin' : ''} aria-hidden="true" />새로고침</button>
      </PageHeader>

      {snapshot.error ? <Notice tone="danger" title="서버 연결을 확인하세요">{snapshot.error.message}</Notice> : null}

      <Ledger className="grid-cols-2 xl:grid-cols-4">
        {counts.map(([label, value, href]) => <StatTile key={label} label={label} value={value ?? '—'} secondary="현재 카탈로그 기준" href={href} />)}
      </Ledger>

      <div className="grid gap-8 xl:grid-cols-[1.5fr_1fr]">
        <Section title="OGC 서비스" aside="Capabilities 실응답 기준">
          <TableWrap label="OGC 서비스 상태">
            <thead><tr><Th>서비스</Th><Th>상태</Th><Th>응답</Th></tr></thead>
            <tbody>
              {snapshot.services.map((service) => (
                <tr key={service.id}>
                  <Td label="서비스" className="font-semibold">{service.label}</Td>
                  <Td label="상태"><StatusBadge state={service.state} /></Td>
                  <Td label="응답" className="font-mono text-xs text-muted">{service.detail}</Td>
                </tr>
              ))}
            </tbody>
          </TableWrap>
        </Section>

        <div className="flex flex-col gap-8">
          <Section title="서버 응답" aside="Health probe">
            <FieldGrid label="서버 응답">
              <Field label="준비 상태"><StatusBadge state={snapshot.ready ? 'healthy' : snapshot.live ? 'degraded' : 'offline'} /></Field>
              <Field label="응답 시간"><span className="num font-mono">{snapshot.responseTimeMs ?? '—'}</span> <span className="text-xs text-muted">ms</span></Field>
              <Field label="버전"><span className="font-mono">{snapshot.version}</span></Field>
              <Field label="빌드"><span className="font-mono break-all">{snapshot.build}</span></Field>
            </FieldGrid>
          </Section>
          {/* 기본 연결은 이 장비의 서버다 — 그때만 서비스 시작 · 종료를 보인다(components/service-control.tsx). */}
          {snapshot.server.id === DEFAULT_SERVER_ID ? <ServiceControl onSettled={() => void refresh()} /> : null}
        </div>
      </div>

      <Section title="시스템 응답 원본">
        <JsonViewer value={snapshot.system ?? { state: snapshot.state, message: '시스템 상태 응답이 없습니다.' }} className="max-h-72" />
      </Section>
    </div>
  );
}
