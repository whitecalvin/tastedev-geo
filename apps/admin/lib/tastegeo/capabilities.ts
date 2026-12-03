export const services = {
  wms: { label: 'WMS', endpoint: '/wms', version: '1.3.0' },
  wfs: { label: 'WFS', endpoint: '/wfs', version: '2.0.0' },
  wmts: { label: 'WMTS', endpoint: '/gwc/service/wmts', version: '1.0.0' },
  wcs: { label: 'WCS', endpoint: '/wcs', version: '1.0.0' },
} as const;

export type ServiceId = keyof typeof services;
export function isServiceId(value: string): value is ServiceId { return value in services; }

export function capabilitiesQuery(id: ServiceId): URLSearchParams {
  return new URLSearchParams({ SERVICE: services[id].label, REQUEST: 'GetCapabilities' });
}

/** Reads only the root metadata; never resolves a DTD or expands XML entities. */
export function capabilitiesVersion(xml: string, id: ServiceId): string | null {
  let source = xml.trimStart();
  while (source.startsWith('<?') || source.startsWith('<!--') || source.startsWith('<!DOCTYPE')) {
    if (source.startsWith('<?') || source.startsWith('<!--')) {
      const endToken = source.startsWith('<?') ? '?>' : '-->';
      const end = source.indexOf(endToken); if (end < 0) return null;
      source = source.slice(end + endToken.length).trimStart();
    } else {
      let quote = '', end = -1;
      for (let i = 9; i < source.length; i++) {
        const c = source[i];
        if (quote) { if (c === quote) quote = ''; }
        else if (c === '"' || c === "'") quote = c;
        else if (c === '[') return null;
        else if (c === '>') { end = i; break; }
      }
      if (end < 0) return null;
      source = source.slice(end + 1).trimStart();
    }
  }
  const name = /^<([\p{L}_][\p{L}\p{N}_.:-]*)(?=[\s/>])/u.exec(source);
  if (!name) return null;
  const local = name[1].split(':').at(-1);
  const roots = { wms: ['WMS_Capabilities', 'WMT_MS_Capabilities'], wfs: ['WFS_Capabilities'], wcs: ['Capabilities', 'WCS_Capabilities'], wmts: ['Capabilities'] };
  if (!local || !roots[id].includes(local)) return null;
  let rest = source.slice(name[0].length), version: string | null = null;
  while (rest.length) {
    rest = rest.trimStart();
    if (rest.startsWith('>') || rest.startsWith('/>')) return version;
    const attribute = /^([\p{L}_][\p{L}\p{N}_.:-]*)\s*=\s*(["'])/u.exec(rest);
    if (!attribute) return null;
    rest = rest.slice(attribute[0].length);
    const end = rest.indexOf(attribute[2]); if (end < 0) return null;
    const value = rest.slice(0, end); rest = rest.slice(end + 1);
    if (attribute[1] === 'version') {
      if (version || !/^\d{1,2}\.\d{1,2}\.\d{1,2}$/.test(value)) return null;
      version = value;
    }
  }
  return null;
}
