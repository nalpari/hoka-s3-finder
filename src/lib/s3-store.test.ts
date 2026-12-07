import { test } from 'node:test';
import assert from 'node:assert/strict';
import { createS3Store, copySource } from './s3-store.ts';
import { RemoveError } from './s3-ops.ts';
import { fakeSender, awsError } from './test-sender.ts';

test('copySource는 key를 경로 조각별로 인코딩', () => {
  assert.equal(copySource('b', '가 나/x+y.png'), 'b/%EA%B0%80%20%EB%82%98/x%2By.png');
});
test('list는 ContinuationToken으로 끝까지 읽는다', async () => {
  const s3 = fakeSender({
    ListObjectsV2Command: [
      { Contents: [{ Key: 'a', Size: 1, LastModified: new Date(0) }], IsTruncated: true, NextContinuationToken: 't' },
      { Contents: [{ Key: 'b', Size: 2, LastModified: new Date(0) }], IsTruncated: false },
    ],
  });
  const items = await createS3Store(s3).list('bk', 'p/');
  assert.deepEqual(items, [
    { key: 'a', size: 1, lastModified: '1970-01-01T00:00:00.000Z' },
    { key: 'b', size: 2, lastModified: '1970-01-01T00:00:00.000Z' },
  ]);
  assert.equal(s3.sent[1].input.ContinuationToken, 't');
  assert.equal(s3.sent[0].input.Prefix, 'p/');
});
test('remove는 DeleteObjects 응답의 Errors가 있으면 실패 key 전부를 담은 RemoveError', async () => {
  const s3 = fakeSender({ DeleteObjectsCommand: [{ Errors: [{ Key: 'a', Code: 'AccessDenied' }, { Key: 'b', Code: 'AccessDenied' }] }] });
  await assert.rejects(createS3Store(s3).remove('bk', ['a', 'b', 'c']), (e: unknown) =>
    e instanceof RemoveError && e.keys.join() === 'a,b');
});
test('remove는 1,000개씩 나눠 보낸다', async () => {
  const s3 = fakeSender({ DeleteObjectsCommand: [{}] });
  await createS3Store(s3).remove('bk', Array.from({ length: 1001 }, (_, i) => `k${i}`));
  assert.deepEqual(s3.sent.map(s => s.input.Delete.Objects.length), [1000, 1]);
});
test('exists는 NotFound면 false, 그 밖의 오류는 throw', async () => {
  assert.equal(await createS3Store(fakeSender({ HeadObjectCommand: [{}] })).exists('bk', 'a'), true);
  assert.equal(await createS3Store(fakeSender({ HeadObjectCommand: [awsError('NotFound')] })).exists('bk', 'a'), false);
  await assert.rejects(createS3Store(fakeSender({ HeadObjectCommand: [awsError('AccessDenied')] })).exists('bk', 'a'));
});
test('copy는 인코딩한 CopySource로 대상 key에 복사', async () => {
  const s3 = fakeSender({ CopyObjectCommand: [{}] });
  await createS3Store(s3).copy('bk', 'a b/1', 'z/1');
  assert.deepEqual(s3.sent[0].input, { Bucket: 'bk', Key: 'z/1', CopySource: 'bk/a%20b/1' });
});
