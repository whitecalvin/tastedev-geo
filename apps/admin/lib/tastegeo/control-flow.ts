import { k } from '@/lib/i18n/format';

// 요청 제한 — TASTEGEO 의 /admin/control-flow(data_dir/controlflow.properties, GeoServer control-flow 확장과 같은 형식).
// 화면은 본문을 그대로 편집하고, 양식은 본문에 한 줄을 만들어 준다.

export type FlowRule = { key: string; kind: 'concurrency' | 'rate'; limit: number; active?: number; waiting?: number; refused: number; windowSeconds?: number; delaySeconds?: number | null };
export type FlowProblem = { line: number; code: string };
export type ControlFlow = { configurable: boolean; file: string; text: string; timeoutSeconds: number | null; requestTimeoutSeconds: number; rules: FlowRule[]; problems: FlowProblem[] };

export const FLOW_TARGETS = ['service', 'user', 'role', 'ip', 'address', 'user-rate', 'ip-rate', 'timeout', 'blacklist', 'whitelist'] as const;
export type FlowTarget = (typeof FLOW_TARGETS)[number];

export const TARGET_LABELS: Record<FlowTarget, string> = {
  service: k('서비스의 동시 요청'),
  user: k('사용자마다 동시 요청'),
  role: k('역할의 동시 요청'),
  ip: k('IP 주소마다 동시 요청'),
  address: k('특정 IP 주소의 동시 요청'),
  'user-rate': k('사용자마다 기간당 요청 수'),
  'ip-rate': k('IP 주소마다 기간당 요청 수'),
  timeout: k('최대 대기 시간(초)'),
  blacklist: k('차단할 IP 주소'),
  whitelist: k('허용할 IP 주소(나머지는 차단)'),
};

export const FLOW_UNITS: Record<string, string> = { s: k('초'), m: k('분'), h: k('시간'), d: k('일') };

export const PROBLEM_LABELS: Record<string, string> = {
  syntax: k('「이름=값」 형식이 아닙니다.'),
  duplicate: k('같은 이름의 규칙이 이미 있습니다.'),
  'too-many': k('규칙이 너무 많습니다.'),
  unknown: k('알 수 없는 규칙입니다.'),
  unsupported: k('지원하지 않는 규칙입니다.'),
  number: k('1 이상의 정수를 입력하세요.'),
  rate: k('「30/s」 또는 「30/s;3s」 형식으로 입력하세요(s · m · h · d).'),
  address: k('IP 주소 형식이 올바르지 않습니다.'),
};

export type FlowForm = { target: FlowTarget; service: string; request: string; name: string; value: string; unit: string; delay: string };

/** 양식의 값으로 규칙 한 줄을 만든다. 빠진 값이 있으면 null(값의 형식은 서버가 검사한다). */
export function ruleLine(form: FlowForm): string | null {
  const value = form.value.trim();
  const name = form.name.trim();
  if (!value || /[\r\n]/.test(value + name + form.request)) return null;
  const request = form.request.trim().toLowerCase();
  const operation = form.service ? `.${form.service}${request ? `.${request}` : ''}` : '';
  const rate = () => `${value}/${form.unit}${form.delay.trim() ? `;${form.delay.trim()}s` : ''}`;
  switch (form.target) {
    case 'service': return `ows${operation || '.global'}=${value}`;
    case 'user': case 'ip': case 'timeout': return `${form.target}=${value}`;
    case 'role': return name ? `role.${name}=${value}` : null;
    case 'address': return name ? `ip.${name}=${value}` : null;
    case 'user-rate': return `user.ows${operation}=${rate()}`;
    case 'ip-rate': return `ip.ows${operation}=${rate()}`;
    case 'blacklist': case 'whitelist': return `ip.${form.target}=${value}`;
  }
}

/** 본문에 규칙을 넣는다 — 같은 이름의 줄이 있으면 그 줄을 바꾼다. */
export function putRule(text: string, line: string): string {
  const keyOf = (one: string) => one.split('=', 1)[0].trim().toLowerCase();
  const lines = text.split(/\r?\n/);
  const at = lines.findIndex((one) => one.includes('=') && !/^\s*[#!]/.test(one) && keyOf(one) === keyOf(line));
  if (at >= 0) { lines[at] = line; return lines.join('\n'); }
  const body = text.replace(/\s+$/, '');
  return `${body}${body ? '\n' : ''}${line}\n`;
}
