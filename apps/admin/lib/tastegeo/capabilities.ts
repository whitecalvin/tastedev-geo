export const services = {
  wms: { label: 'WMS', endpoint: '/wms', version: '1.3.0' },
  wfs: { label: 'WFS', endpoint: '/wfs', version: '2.0.0' },
  wmts: { label: 'WMTS', endpoint: '/gwc/service/wmts', version: '1.0.0' },
  wcs: { label: 'WCS', endpoint: '/wcs', version: '1.0.0' },
} as const;

export type ServiceId = keyof typeof services;
export function isServiceId(value: string): value is ServiceId { return value in services; }

export function capabilitiesQuery(id: ServiceId): URLSearchParams {
  return new URLSearchParams({ SERVICE: services[id].label, REQUEST: 'GetCapabilities', VERSION: services[id].version });
}
