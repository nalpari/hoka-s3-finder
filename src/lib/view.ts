export const MAX_FOLDER_OBJECTS = 1000;

export type S3Item = { key: string; size: number; lastModified: string }; // ISO 문자열

// 화면과 서버가 같이 쓰는 순수 함수. docs/design/s3-explorer.html의 같은 이름 함수와 같은 규칙.

export type Entry =
  | { kind: 'folder'; key: string; name: string; count: number; size: number; lastModified: string }
  | { kind: 'file'; key: string; name: string; size: number; lastModified: string };
export type SortKey = 'name' | 'size' | 'lastModified';

const IMAGE = ['jpg', 'jpeg', 'png', 'gif', 'webp'];
const TEXT = ['txt', 'csv', 'json', 'xml', 'log', 'svg', 'html'];

const extension = (key: string) => (key.split('/').pop()!.match(/\.([^.]+)$/)?.[1] ?? '').toLowerCase();

export function previewKind(key: string): 'image' | 'text' | 'other' {
  const ext = extension(key);
  return IMAGE.includes(ext) ? 'image' : TEXT.includes(ext) ? 'text' : 'other';
}

// 접두어 바로 아래의 폴더(하위 전체 합계)와 파일. 표식 객체(key === prefix)는 빠진다.
export function folderEntries(items: S3Item[], prefix: string): Entry[] {
  const folders = new Map<string, Extract<Entry, { kind: 'folder' }>>();
  const files: Entry[] = [];
  for (const item of items) {
    if (!item.key.startsWith(prefix) || item.key === prefix) continue;
    const rest = item.key.slice(prefix.length);
    const cut = rest.indexOf('/');
    if (cut === -1) {
      files.push({ kind: 'file', ...item, name: rest });
      continue;
    }
    const key = prefix + rest.slice(0, cut + 1);
    const folder = folders.get(key) ?? { kind: 'folder', key, name: rest.slice(0, cut), count: 0, size: 0, lastModified: '' };
    folder.count++;
    folder.size += item.size;
    if (item.lastModified > folder.lastModified) folder.lastModified = item.lastModified;
    folders.set(key, folder);
  }
  return [...folders.values(), ...files];
}

export function searchEntries(items: S3Item[], query: string): Entry[] {
  const needle = query.toLowerCase();
  return items
    .filter(i => !i.key.endsWith('/') && i.key.toLowerCase().includes(needle))
    .map(i => ({ kind: 'file', ...i, name: i.key }));
}

export function sortEntries(entries: Entry[], key: SortKey, dir: 'asc' | 'desc'): Entry[] {
  const sign = dir === 'asc' ? 1 : -1;
  return [...entries].sort((a, b) => {
    if (a.kind !== b.kind) return a.kind === 'folder' ? -1 : 1;
    if (key === 'name') return sign * a.name.localeCompare(b.name, 'ko');
    if (key === 'size') return sign * (a.size - b.size);
    return sign * a.lastModified.localeCompare(b.lastModified);
  });
}

export function plannedMoves(items: S3Item[], entry: Entry, to: string): [string, string][] {
  if (entry.kind === 'file') return [[entry.key, to]];
  return items
    .filter(i => i.key.startsWith(entry.key))
    .map(i => [i.key, to + i.key.slice(entry.key.length)]);
}

export function renameProblem(items: S3Item[], entry: Entry, to: string): string {
  if (!to) return '새 key 를 입력하세요.';
  if (to.startsWith('/')) return 'key 는 / 로 시작할 수 없습니다.';
  if (to === entry.key) return '지금 key 와 같습니다.';
  if (entry.kind === 'folder' && !to.endsWith('/')) return '폴더는 / 로 끝나야 합니다.';
  if (entry.kind === 'file' && to.endsWith('/')) return '파일 key 는 / 로 끝날 수 없습니다.';
  if (entry.kind === 'folder' && to.startsWith(entry.key)) return '폴더를 자기 안으로 옮길 수 없습니다.';
  const keys = new Set(items.map(i => i.key));
  const hit = plannedMoves(items, entry, to).find(([, target]) => keys.has(target));
  if (hit) return `이미 있는 key 입니다: ${hit[1]}`;
  return '';
}

export function fmtSize(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  const units = ['KB', 'MB', 'GB'];
  let value = bytes / 1024;
  let i = 0;
  while (value >= 1024 && i < units.length - 1) {
    value /= 1024;
    i++;
  }
  return `${value.toFixed(1)} ${units[i]}`;
}

// ISO 시각을 이 PC의 로컬 시각 'YYYY-MM-DD HH:mm'으로. 빈 값은 '—'.
export function fmtDate(iso: string): string {
  if (!iso) return '—';
  const d = new Date(iso);
  const p = (n: number) => String(n).padStart(2, '0');
  return `${d.getFullYear()}-${p(d.getMonth() + 1)}-${p(d.getDate())} ${p(d.getHours())}:${p(d.getMinutes())}`;
}

// key가 들어 있는 폴더의 접두어. 'bo/x.png' → 'bo/', 'bo/2026/' → 'bo/'.
export function parentOf(key: string): string {
  const body = key.endsWith('/') ? key.slice(0, -1) : key;
  return body.slice(0, body.lastIndexOf('/') + 1);
}
