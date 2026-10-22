const allowed = new Set(['SERVICE', 'VERSION', 'REQUEST', 'LAYERS', 'QUERY_LAYERS', 'STYLES', 'CRS', 'SRS', 'BBOX', 'WIDTH', 'HEIGHT', 'FORMAT', 'TRANSPARENT', 'INFO_FORMAT', 'I', 'J', 'X', 'Y', 'FEATURE_COUNT',
  'LAYER', 'STYLE', 'RULE', 'SCALE', 'LEGEND_OPTIONS', 'BUFFER', 'FORMAT_OPTIONS']);

export function mapQuery(source: URLSearchParams): URLSearchParams {
  const query = new URLSearchParams();
  for (const [key, value] of source) {
    const upper = key.toUpperCase();
    if (allowed.has(upper) && value.length <= 2_048) query.set(upper, value);
  }
  query.set('SERVICE', 'WMS');
  if (!query.has('REQUEST')) query.set('REQUEST', 'GetMap');
  return query;
}
