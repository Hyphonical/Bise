import type { SearchHit, StatusPayload } from './types';

export const store = $state({
  status: null as StatusPayload | null,
  results: [] as SearchHit[],
  progress: null as string | null,
  searchError: null as string | null,
  statusError: null as string | null
});
