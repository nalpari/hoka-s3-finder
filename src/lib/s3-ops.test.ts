import { test } from 'node:test';
import assert from 'node:assert/strict';
import { renameEntry, deleteEntry, OpError, RemoveError, type S3Item, type Store } from './s3-ops.ts';
import type { Bucket } from './buckets.ts';

const contents: Bucket = { name: 'hoka-qd-contents', writable: true };
const readonly: Bucket = { name: 'hoka-qd-interface-data' };

type FakeOptions = { failCopyOn?: string; failRemoveOn?: string };

function fake(keys: string[], opts: FakeOptions = {}) {
  const items = new Map<string, S3Item>(
    keys.map(key => [key, { key, size: 1, lastModified: '2026-12-01T00:00:00.000Z' }]),
  );
  const calls: string[] = [];
  const store: Store & { calls: string[]; keys(): string[] } = {
    calls,
    keys: () => [...items.keys()].sort(),
    async list(_bucket, prefix) {
      calls.push(`list ${prefix}`);
      return [...items.values()].filter(i => i.key.startsWith(prefix));
    },
    async exists(_bucket, key) {
      calls.push(`exists ${key}`);
      return items.has(key);
    },
    async copy(_bucket, from, to) {
      calls.push(`copy ${from} ${to}`);
      if (from === opts.failCopyOn) throw new Error(`copy failed: ${from}`);
      const src = items.get(from);
      if (!src) throw new Error(`no such key: ${from}`);
      items.set(to, { ...src, key: to });
    },
    async remove(_bucket, keys) {
      calls.push(`remove ${keys.join(',')}`);
      const failed: string[] = [];
      for (const k of keys) {
        if (k === opts.failRemoveOn) failed.push(k);
        else items.delete(k);
      }
      if (failed.length > 0) throw new RemoveError(failed, 'AccessDenied');
    },
  };
  return store;
}

test('파일 이름 바꾸기: 복사 후 원본 삭제', async () => {
  const s = fake(['a/x.png']);
  assert.equal(await renameEntry(s, contents, 'a/x.png', 'b/y.png'), 1);
  assert.deepEqual(s.keys(), ['b/y.png']);
});
test('폴더 이름 바꾸기: 전부 복사한 뒤에야 원본 삭제', async () => {
  const s = fake(['a/1', 'a/2', 'a/c/3']);
  assert.equal(await renameEntry(s, contents, 'a/', 'z/'), 3);
  assert.deepEqual(s.keys(), ['z/1', 'z/2', 'z/c/3']);
  const firstRemove = s.calls.findIndex(c => c.startsWith('remove'));
  assert.equal(s.calls.slice(0, firstRemove).filter(c => c.startsWith('copy')).length, 3);
});
test('복사 중 실패하면 만든 복사본만 지우고 원본은 그대로', async () => {
  const s = fake(['a/1', 'a/2', 'a/3'], { failCopyOn: 'a/3' });
  await assert.rejects(renameEntry(s, contents, 'a/', 'z/'), OpError);
  assert.deepEqual(s.keys(), ['a/1', 'a/2', 'a/3']);
});
test('대상 key가 있으면 아무것도 바꾸지 않고 거부(파일)', async () => {
  const s = fake(['a/x', 'b/x']);
  await assert.rejects(renameEntry(s, contents, 'a/x', 'b/x'), OpError);
  assert.deepEqual(s.keys(), ['a/x', 'b/x']);
});
test('대상 폴더에 겹치는 key가 하나라도 있으면 거부(폴더)', async () => {
  const s = fake(['a/1', 'a/2', 'z/2']);
  await assert.rejects(renameEntry(s, contents, 'a/', 'z/'), OpError);
  assert.equal(s.calls.filter(c => c.startsWith('copy')).length, 0);
});
test('폴더를 자기 하위로 옮기기 거부', async () => {
  await assert.rejects(renameEntry(fake(['a/1']), contents, 'a/', 'a/b/'), OpError);
});
test('잘못된 대상 거부: 같은 key, 빈 값, / 로 시작, 파일↔폴더 종류 불일치', async () => {
  for (const [from, to] of [['a/x', 'a/x'], ['a/x', ''], ['a/x', '/b'], ['a/x', 'b/'], ['a/', 'b']]) {
    await assert.rejects(renameEntry(fake(['a/x']), contents, from, to), OpError);
  }
});
test('1,000개 넘는 폴더는 이름 바꾸기·삭제 모두 거부', async () => {
  const keys = Array.from({ length: 1001 }, (_, i) => `a/${i}`);
  await assert.rejects(renameEntry(fake(keys), contents, 'a/', 'z/'), OpError);
  await assert.rejects(deleteEntry(fake(keys), contents, 'a/'), OpError);
});
test('1,000개 폴더는 허용', async () => {
  const keys = Array.from({ length: 1000 }, (_, i) => `a/${i}`);
  assert.equal(await deleteEntry(fake(keys), contents, 'a/'), 1000);
});
test('읽기 전용 버킷은 Store를 부르지 않고 거부', async () => {
  const s = fake(['a/x']);
  await assert.rejects(renameEntry(s, readonly, 'a/x', 'b/x'), OpError);
  await assert.rejects(deleteEntry(s, readonly, 'a/x'), OpError);
  assert.deepEqual(s.calls, []);
});
test('폴더 삭제는 접두어 아래만 지운다', async () => {
  const s = fake(['a/1', 'a/2', 'ab/3']);
  assert.equal(await deleteEntry(s, contents, 'a/'), 2);
  assert.deepEqual(s.keys(), ['ab/3']);
});
test('없는 파일·빈 폴더 삭제는 OpError', async () => {
  await assert.rejects(deleteEntry(fake([]), contents, 'a/x'), OpError);
  await assert.rejects(deleteEntry(fake([]), contents, 'a/'), OpError);
});
test('원본 삭제가 일부 실패하면 복사본은 남기고 남은 원본을 알린다', async () => {
  const s = fake(['a/1', 'a/2'], { failRemoveOn: 'a/2' });
  await assert.rejects(renameEntry(s, contents, 'a/', 'z/'), (e: Error) =>
    e instanceof OpError && /원본 1개를 지우지 못했습니다/.test(e.message) && e.message.includes('a/2'));
  assert.deepEqual(s.keys(), ['a/2', 'z/1', 'z/2']);
});
test('폴더 표식 객체도 함께 옮기고 지우며 개수에 넣는다', async () => {
  const s = fake(['a/', 'a/1']);
  assert.equal(await renameEntry(s, contents, 'a/', 'z/'), 2);
  assert.deepEqual(s.keys(), ['z/', 'z/1']);
  assert.equal(await deleteEntry(s, contents, 'z/'), 2);
  assert.deepEqual(s.keys(), []);
});
