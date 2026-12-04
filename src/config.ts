import type { Bucket } from './lib/buckets.ts';

// 빌드마다 바꾸는 유일한 파일. 다른 프로젝트용 빌드는 이 값만 바꾼다.
export const CONFIG: {
  profile: string;
  region: string;
  buckets: readonly Bucket[];
} = {
  // ~/.aws/config의 프로필 이름. HOKA SSO 정보를 받으면 확정한다.
  profile: 'hoka-qd',
  region: 'ap-northeast-2',
  buckets: [
    { name: 'hoka-qd-contents', writable: true, publicBaseUrl: 'https://hoka-qd-contents.innoplecloud.net' },
    { name: 'hoka-qd-interface-data' },
  ],
};
