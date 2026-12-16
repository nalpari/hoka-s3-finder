import type { Bucket } from './lib/buckets.ts';
import raw from '../config.json';

// 빌드마다 바꾸는 유일한 파일은 루트의 config.json(Rust 쪽과 공용)이다.
export const CONFIG: {
  sso: { startUrl: string; region: string; roleName: string };
  region: string;
  // 환경(QD·PRD)마다 AWS 계정이 다르고, 첫 환경이 기본이다.
  envs: readonly { name: string; accountId: string; buckets: readonly Bucket[] }[];
} = raw;
