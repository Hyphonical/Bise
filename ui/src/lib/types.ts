export type PieceLocation =
  | { kind: 'image' }
  | { kind: 'video'; start_ms: number; end_ms: number };

export interface SearchHit {
  path: string;
  score: number;
  location: PieceLocation;
}

export function locationLabel(hit: SearchHit): string | null {
  const location = hit.location;

  if (location.kind === 'video') {
    if (location.start_ms === 0) {
      return `${(location.end_ms / 1000).toFixed(2)} s`;
    }
    return `${location.start_ms}–${location.end_ms} ms`;
  }

  return null;
}

export interface StatusPayload {
  ok: boolean;
  root?: string;
  count?: number;
}

export interface SearchInput {
  query: string;
  weight: number;
  limit: number;
  images: AttachedImage[];
  not: string;
  negativeWeight: number;
  mediaType: string;
}

export interface AttachedImage {
  file: File;
  previewUrl: string;
  name: string;
  weight: number;
}
