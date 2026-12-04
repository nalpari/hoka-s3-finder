import type { Bucket } from './buckets.ts';

export const MAX_FOLDER_OBJECTS = 1000;

export type S3Item = { key: string; size: number; lastModified: string }; // ISO 문자열

// 사용자에게 그대로 보여 줄 메시지를 가진 오류.
export class OpError extends Error {
  constructor(message: string) {
    super(message);
    this.name = 'OpError';
  }
}

// 일부 key를 지우지 못했을 때 Store가 던진다.
export class RemoveError extends Error {
  keys: string[];
  code: string;
  constructor(keys: string[], code: string) {
    super(`${keys.length}개를 지우지 못했습니다 (${code}): ${keys.join(', ')}`);
    this.name = 'RemoveError';
    this.keys = keys;
    this.code = code;
  }
}

export interface Store {
  list(bucket: string, prefix: string): Promise<S3Item[]>; // 접두어 아래 전부(페이지 끝까지)
  exists(bucket: string, key: string): Promise<boolean>;
  copy(bucket: string, from: string, to: string): Promise<void>;
  remove(bucket: string, keys: string[]): Promise<void>; // 하나라도 실패하면 RemoveError
}

const isFolder = (key: string) => key.endsWith('/');
const reason = (e: unknown) => (e instanceof Error ? e.message : String(e));

function assertWritable(bucket: Bucket) {
  if (bucket.writable !== true) throw new OpError(`읽기 전용 버킷입니다: ${bucket.name}`);
}

async function folderItems(store: Store, bucket: Bucket, prefix: string): Promise<S3Item[]> {
  const items = await store.list(bucket.name, prefix);
  if (items.length === 0) throw new OpError(`비어 있거나 없는 폴더입니다: ${prefix}`);
  if (items.length > MAX_FOLDER_OBJECTS) {
    throw new OpError(`폴더 안 객체가 1,000개를 넘습니다 (${items.length}개): ${prefix}`);
  }
  return items;
}

// 순서가 안전장치다: 검사 → 전부 복사 → 원본 삭제.
export async function renameEntry(store: Store, bucket: Bucket, from: string, to: string): Promise<number> {
  assertWritable(bucket);
  if (to === '' || to.startsWith('/')) throw new OpError(`잘못된 대상 key입니다: ${to}`);
  if (to === from) throw new OpError('바뀐 이름이 없습니다');
  if (isFolder(from) !== isFolder(to)) throw new OpError('파일과 폴더는 서로 바꿀 수 없습니다 (끝의 / 확인)');
  if (isFolder(from) && to.startsWith(from)) throw new OpError(`폴더를 자기 안으로 옮길 수 없습니다: ${from} → ${to}`);

  let pairs: [string, string][];
  if (isFolder(from)) {
    const sources = await folderItems(store, bucket, from);
    pairs = sources.map(i => [i.key, to + i.key.slice(from.length)]);
    const existing = new Set((await store.list(bucket.name, to)).map(i => i.key));
    const clash = pairs.find(([, t]) => existing.has(t));
    if (clash) throw new OpError(`이미 있는 key입니다: ${clash[1]}`);
  } else {
    if (!(await store.exists(bucket.name, from))) throw new OpError(`없는 key입니다: ${from}`);
    if (await store.exists(bucket.name, to)) throw new OpError(`이미 있는 key입니다: ${to}`);
    pairs = [[from, to]];
  }

  // ponytail: 순차 복사라 1,000개면 수십 초, 느리면 동시 실행 수를 제한해 병렬화
  const made: string[] = [];
  for (const [source, target] of pairs) {
    try {
      await store.copy(bucket.name, source, target);
    } catch (e) {
      try {
        if (made.length > 0) await store.remove(bucket.name, made);
      } catch (cleanup) {
        throw new OpError(`복사 실패: ${source} (${reason(e)}). 복사본 정리에도 실패했습니다: ${reason(cleanup)}`);
      }
      throw new OpError(`복사 실패: ${source} (${reason(e)}). 만든 복사본 ${made.length}개를 지웠고 원본은 그대로입니다`);
    }
    made.push(target);
  }

  // 원본 삭제가 실패해도 복사본은 지우지 않는다. 새 위치는 이미 완전하다.
  try {
    await store.remove(bucket.name, pairs.map(([source]) => source));
  } catch (e) {
    const head = `이름 바꾸기는 끝났지만 원본 ${e instanceof RemoveError ? `${e.keys.length}개를` : '일부를'} 지우지 못했습니다. 원래 위치 ${from}을 삭제해 정리하세요`;
    throw new OpError(`${head}: ${e instanceof RemoveError ? e.keys.join(', ') : reason(e)}`);
  }
  return pairs.length;
}

export async function deleteEntry(store: Store, bucket: Bucket, key: string): Promise<number> {
  assertWritable(bucket);
  if (isFolder(key)) {
    const keys = (await folderItems(store, bucket, key)).map(i => i.key);
    await store.remove(bucket.name, keys);
    return keys.length;
  }
  if (!(await store.exists(bucket.name, key))) throw new OpError(`없는 key입니다: ${key}`);
  await store.remove(bucket.name, [key]);
  return 1;
}
