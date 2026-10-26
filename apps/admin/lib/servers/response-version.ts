/** Do not expose a successful body until its target is checked after EOF.
 * Admin consumers already read complete JSON/text/PNG bodies. Null bodies (204,
 * HEAD) stay null and status/headers are preserved. No credential enters this helper. */
export async function revalidateResponse(response: Response, validate: () => Promise<Response | null>): Promise<Response> {
  if (!response.ok) return response;
  const hadBody = response.body !== null;
  const body = await response.arrayBuffer();
  const denied = await validate();
  return denied ?? new Response(hadBody ? body : null, { status: response.status, statusText: response.statusText, headers: response.headers });
}
