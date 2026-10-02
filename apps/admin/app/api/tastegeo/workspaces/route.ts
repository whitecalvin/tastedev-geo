import { requireApiUser, apiErrorResponse } from '@/lib/tastegeo/auth';
import { tasteGeoJson } from '@/lib/tastegeo/client';
import { extractResourceList } from '@/lib/tastegeo/resources';

export async function GET() {
  const denied = await requireApiUser(); if (denied) return denied;
  try { return Response.json(extractResourceList('workspaces', await tasteGeoJson('/rest/workspaces.json'))); }
  catch (error) { return apiErrorResponse(error); }
}
