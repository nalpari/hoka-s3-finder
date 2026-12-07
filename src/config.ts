import type { Bucket } from './lib/buckets.ts';

// 빌드마다 바꾸는 유일한 파일. 다른 프로젝트용 빌드는 이 값만 바꾼다.
export const CONFIG: {
  sso: { startUrl: string; region: string; accountId: string; roleName: string };
  region: string;
  buckets: readonly Bucket[];
} = {
  // 앱 안 SSO 로그인 접속 정보(비밀 아님).
  sso: {
    startUrl: 'https://identitycenter.amazonaws.com/ssoins-72309d783190510b',
    region: 'ap-northeast-2',
    accountId: '874927897637',
    roleName: '3Top-CustomAccess',
  },
  region: 'ap-northeast-2',
  buckets: [
    { name: 'hoka-qd-contents', writable: true, publicBaseUrl: 'https://hoka-qd-contents.innoplecloud.net' },
    { name: 'hoka-qd-interface-data' },
  ],
};
