import { CONFIG } from '../config.ts';
import { OpError } from './s3-ops.ts';

// writable이 없으면 읽기 전용이다.
export type Bucket = { name: string; writable?: boolean; publicBaseUrl?: string };

export function getBucket(name: string): Bucket {
  const bucket = CONFIG.buckets.find(b => b.name === name);
  if (!bucket) throw new OpError(`알 수 없는 버킷입니다: ${name}`);
  return bucket;
}
