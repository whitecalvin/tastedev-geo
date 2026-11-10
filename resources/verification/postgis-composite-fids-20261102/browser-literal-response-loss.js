(async () => {
  if (location.origin !== 'http://localhost:60427' || new URLSearchParams(location.search).get('__connection') !== 'default') throw new Error('Wrong fixture target');
  const layer = 'qa:literal_assets';
  const id = 'literal_assets.복구 ,/&.71';
  const identity = await (await fetch('/api/auth/identity')).json();
  if (typeof identity.owner !== 'string') throw new Error('Fixture login unavailable');
  const read = async () => {
    const response = await fetch('/api/tastegeo/features?' + new URLSearchParams({ layer, idsJson: JSON.stringify([id]), count: '1', srsName: 'EPSG:3857' }));
    const body = await response.json();
    if (!response.ok || body.features?.length !== 1 || body.features[0].id !== id) throw new Error('Literal identity read failed: ' + response.status);
    return body.features[0];
  };
  if (window.__literalWorkflow) throw new Error('Existing workflow must be resumed');
  const original = await read();
  if (original.properties.label !== 'literal-original') throw new Error('Fixture is not pristine');
  const prepared = await fetch('/api/tastegeo/features/operations?' + new URLSearchParams({ prepare: 'true', layer }));
  const generation = (await prepared.json()).generation;
  if (!prepared.ok || typeof generation !== 'string') throw new Error('Generation unavailable');
  const intent = { layer, operationKey: crypto.randomUUID(), generation, changes: [{ kind: 'update', id, original, properties: { label: 'literal-response-lost' } }] };
  // The server persists the key before execution; no browser storage pointer is created.
  window.__literalWorkflow = { intent, original, serializedIntent: JSON.stringify(intent), evidence: [] };
  const response = await fetch('/api/tastegeo/features/transaction', { method: 'POST', headers: { 'content-type': 'application/json', 'x-tastegeo-draft-owner': identity.owner }, body: JSON.stringify(intent) });
  if (!response.ok) {
    const failure = await response.json();
    throw new Error('Save failed: ' + response.status + ' ' + failure.code);
  }
  await response.body?.cancel();
  window.__literalWorkflow.evidence.push({ phase: 'save-response-body-discarded', status: response.status });
  const current = await read();
  if (current.properties.label !== 'literal-response-lost') throw new Error('Saved literal row is incorrect');
  const query = new URLSearchParams({ key: intent.operationKey, layer, generation });
  const status = await fetch('/api/tastegeo/features/operations?' + query);
  const result = await status.json();
  if (!status.ok || result.state !== 'completed' || result.result?.updated !== 1) throw new Error('Committed result unavailable');
  window.__literalWorkflow.evidence.push({ phase: 'result-query', status: status.status, state: result.state });
  return { intent, operationKey: intent.operationKey, generation, currentId: current.id, currentLabel: current.properties.label, evidence: window.__literalWorkflow.evidence, result };
})()
