import { CopyObjectCommand, DeleteObjectsCommand, HeadObjectCommand, ListObjectsV2Command } from '@aws-sdk/client-s3';
import { RemoveError, type S3Item, type Store } from './s3-ops.ts';

// AWS SDK 클라이언트에서 쓰는 부분만. 테스트는 가짜로 바꾼다.
// eslint-disable-next-line @typescript-eslint/no-explicit-any -- 명령마다 응답 타입이 달라 경계에서만 느슨하게 둔다
export type Sender = { send(command: unknown): Promise<any> };

export type AwsError = { name?: string; $metadata?: { httpStatusCode?: number } };

export function copySource(bucket: string, key: string): string {
  return `${bucket}/${key.split('/').map(encodeURIComponent).join('/')}`;
}

export function createS3Store(client: Sender): Store {
  return {
    async list(bucket, prefix) {
      const items: S3Item[] = [];
      let token: string | undefined;
      do {
        const res = await client.send(new ListObjectsV2Command({ Bucket: bucket, Prefix: prefix, ContinuationToken: token }));
        for (const o of res.Contents ?? []) {
          items.push({ key: o.Key, size: o.Size ?? 0, lastModified: o.LastModified.toISOString() });
        }
        token = res.IsTruncated ? res.NextContinuationToken : undefined;
      } while (token);
      return items;
    },

    async exists(bucket, key) {
      try {
        await client.send(new HeadObjectCommand({ Bucket: bucket, Key: key }));
        return true;
      } catch (e) {
        const err = e as AwsError;
        if (err?.name === 'NotFound' || err?.$metadata?.httpStatusCode === 404) return false;
        throw e;
      }
    },

    async copy(bucket, from, to) {
      await client.send(new CopyObjectCommand({ Bucket: bucket, Key: to, CopySource: copySource(bucket, from) }));
    },

    async remove(bucket, keys) {
      const failed: { Key: string; Code: string }[] = [];
      for (let i = 0; i < keys.length; i += 1000) {
        const chunk = keys.slice(i, i + 1000);
        const res = await client.send(new DeleteObjectsCommand({
          Bucket: bucket,
          Delete: { Objects: chunk.map(Key => ({ Key })), Quiet: true },
        }));
        failed.push(...(res.Errors ?? []));
      }
      if (failed.length > 0) throw new RemoveError(failed.map(f => f.Key), failed[0].Code);
    },
  };
}
