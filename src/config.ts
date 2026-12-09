import type { Bucket } from './lib/buckets.ts';
import raw from '../config.json';

// 빌드마다 바꾸는 유일한 파일은 루트의 config.json(Rust 쪽과 공용)이다.
export const CONFIG: {
  sso: { startUrl: string; region: string; accountId: string; roleName: string };
  region: string;
  buckets: readonly Bucket[];
} = raw;
