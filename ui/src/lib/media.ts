export const VIDEO_EXTENSIONS: Record<string, true> = {
  mp4: true,
  mov: true,
  mkv: true,
  avi: true,
  webm: true,
  m4v: true
};

export function fileName(path: string): string {
  const normalized = path.replace(/\\/g, '/');
  const index = normalized.lastIndexOf('/');

  return index >= 0 ? normalized.slice(index + 1) : normalized;
}

export function isVideo(path: string): boolean {
  const dot = path.lastIndexOf('.');

  if (dot < 0) {
    return false;
  }

  return path.slice(dot + 1).toLowerCase() in VIDEO_EXTENSIONS;
}

export function fileUrl(path: string): string {
  return `/api/file?path=${encodeURIComponent(path)}`;
}
