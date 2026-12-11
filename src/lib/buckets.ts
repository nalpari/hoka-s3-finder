// writable이 없으면 읽기 전용이다.
export type Bucket = { name: string; writable?: boolean; publicBaseUrl?: string; region?: string };
