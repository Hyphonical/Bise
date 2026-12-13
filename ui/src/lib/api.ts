import type { SearchHit, SearchInput, StatusPayload } from './types';

export class ApiError extends Error {
  readonly status: number;

  constructor(status: number, message: string) {
    super(message);
    this.name = 'ApiError';
    this.status = status;
  }
}

async function parseError(response: Response): Promise<ApiError> {
  let message = `${response.status} ${response.statusText}`;

  try {
    const data = await response.json();

    if (data && typeof data.error === 'string' && data.error.trim()) {
      message = data.error;
    }
  } catch {
    // Ignore non-JSON error bodies.
  }

  return new ApiError(response.status, message);
}

async function request<T>(path: string, init: RequestInit = {}): Promise<T> {
  const headers = new Headers(init.headers);

  if (init.body !== undefined && typeof init.body === 'string' && !headers.has('Content-Type')) {
    headers.set('Content-Type', 'application/json');
  }

  const response = await fetch(path, { ...init, headers, credentials: 'same-origin' });
  if (!response.ok) {
    throw await parseError(response);
  }

  if (response.status === 204) {
    return undefined as T;
  }

  const contentType = response.headers.get('content-type') || '';
  if (contentType.includes('application/json')) {
    return (await response.json()) as T;
  }

  return (await response.text()) as unknown as T;
}

interface IndexResponse {
  ok: boolean;
  counts: { images: number; videos: number };
  warning: string | null;
}

export interface BiseApi {
  status(): Promise<StatusPayload>;
  search(input: SearchInput): Promise<SearchHit[]>;
  startIndex(): Promise<IndexResponse>;
}

const http: BiseApi = {
  status: () => request<StatusPayload>('/api/status'),
  search: async (input: SearchInput) => {
    const images = await Promise.all(input.images.map(async (image) => ({
      image: Array.from(new Uint8Array(await image.file.arrayBuffer())),
      weight: image.weight
    })));

    const data = await request<{ results: SearchHit[] }>('/api/search', {
      method: 'POST',
      body: JSON.stringify({
        query: input.query,
        weight: input.weight,
        limit: input.limit,
        image: images[0]?.image ?? null,
        images,
        not: input.not,
        negative_weight: input.negativeWeight,
        media_type: input.mediaType
      })
    });

    return data.results ?? [];
  },
  startIndex: () =>
    request<IndexResponse>('/api/index', { method: 'POST', body: JSON.stringify({}) })
};

export const api: BiseApi = http;
