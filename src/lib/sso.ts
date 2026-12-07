import { mkdir, readFile, writeFile } from 'node:fs/promises';
import os from 'node:os';
import path from 'node:path';
import { CreateTokenCommand, RegisterClientCommand, StartDeviceAuthorizationCommand } from '@aws-sdk/client-sso-oidc';
import { GetRoleCredentialsCommand } from '@aws-sdk/client-sso';
import { OpError } from './s3-ops.ts';
import type { AwsError, Sender } from './s3-store.ts';

// AWS SSO 기기 인증(AWS CLI와 같은 방식). 토큰은 앱 전용 파일에 두고 ~/.aws는 쓰지 않는다.
// shortcut: 토큰 자동 연장(refresh) 없음, 하루 한 번 로그인이 불편하면 CreateToken refresh_token 흐름 추가

export type SsoToken = { accessToken: string; expiresAt: string };
export type PendingLogin = {
  clientId: string; clientSecret: string; deviceCode: string;
  userCode: string; verificationUriComplete: string; interval: number; expiresAt: number;
};
type RoleCredentials = { accessKeyId: string; secretAccessKey: string; sessionToken: string; expiration: Date };

export class LoginRequiredError extends Error {
  constructor() {
    super('AWS 로그인이 필요합니다');
    this.name = 'LoginRequiredError';
  }
}

export const TOKEN_PATH = path.join(os.homedir(), '.hoka-s3-finder', 'sso-token.json');

const wait = (ms: number) => new Promise<void>(resolve => setTimeout(resolve, ms));

export async function startLogin(oidc: Sender, startUrl: string): Promise<PendingLogin> {
  if (!startUrl) throw new OpError('SSO 시작 URL이 설정되지 않았습니다');
  const client = await oidc.send(new RegisterClientCommand({ clientName: 'hoka-s3-finder', clientType: 'public' }));
  const auth = await oidc.send(new StartDeviceAuthorizationCommand({
    clientId: client.clientId, clientSecret: client.clientSecret, startUrl,
  }));
  return {
    clientId: client.clientId, clientSecret: client.clientSecret, deviceCode: auth.deviceCode,
    userCode: auth.userCode, verificationUriComplete: auth.verificationUriComplete,
    interval: auth.interval ?? 5, expiresAt: Date.now() + auth.expiresIn * 1000,
  };
}

// 사용자가 브라우저에서 승인할 때까지 기다린다. 거부·만료면 OpError.
export async function finishLogin(
  oidc: Sender, pending: PendingLogin, tokenPath: string,
  sleep: (ms: number) => Promise<void> = wait, now: () => number = Date.now,
): Promise<SsoToken> {
  let interval = pending.interval;
  for (;;) {
    if (now() >= pending.expiresAt) throw new OpError('로그인 시간이 지났습니다. 다시 로그인하세요');
    try {
      const res = await oidc.send(new CreateTokenCommand({
        clientId: pending.clientId, clientSecret: pending.clientSecret, deviceCode: pending.deviceCode,
        grantType: 'urn:ietf:params:oauth:grant-type:device_code',
      }));
      const token: SsoToken = { accessToken: res.accessToken, expiresAt: new Date(now() + res.expiresIn * 1000).toISOString() };
      await mkdir(path.dirname(tokenPath), { recursive: true, mode: 0o700 });
      await writeFile(tokenPath, JSON.stringify(token), { mode: 0o600 });
      return token;
    } catch (e) {
      const name = (e as AwsError)?.name;
      if (name === 'SlowDownException') interval += 5;
      else if (name === 'AccessDeniedException') throw new OpError('브라우저에서 로그인을 거부했습니다');
      else if (name === 'ExpiredTokenException') throw new OpError('로그인 시간이 지났습니다. 다시 로그인하세요');
      else if (name !== 'AuthorizationPendingException') throw e;
    }
    await sleep(interval * 1000);
  }
}

export async function readToken(tokenPath: string, now: () => number = Date.now): Promise<SsoToken> {
  let token: SsoToken;
  try {
    token = JSON.parse(await readFile(tokenPath, 'utf8'));
  } catch {
    throw new LoginRequiredError(); // 없거나 깨진 파일은 다시 로그인하면 덮어쓴다
  }
  if (!token.accessToken || !(Date.parse(token.expiresAt) > now())) throw new LoginRequiredError();
  return token;
}

// S3Client의 credentials 공급자. 받은 자격 증명은 만료 5분 전까지 다시 쓴다.
export function roleCredentials(sso: Sender, tokenPath: string, target: { accountId: string; roleName: string }) {
  let cached: RoleCredentials | undefined;
  return async (): Promise<RoleCredentials> => {
    if (cached && cached.expiration.getTime() - 5 * 60_000 > Date.now()) return cached;
    const { accessToken } = await readToken(tokenPath);
    let res;
    try {
      res = await sso.send(new GetRoleCredentialsCommand({ accessToken, accountId: target.accountId, roleName: target.roleName }));
    } catch (e) {
      if ((e as AwsError)?.name === 'UnauthorizedException') throw new LoginRequiredError();
      throw e;
    }
    const c = res.roleCredentials;
    cached = { accessKeyId: c.accessKeyId, secretAccessKey: c.secretAccessKey, sessionToken: c.sessionToken, expiration: new Date(c.expiration) };
    return cached;
  };
}
