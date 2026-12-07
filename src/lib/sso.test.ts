import { test } from 'node:test';
import assert from 'node:assert/strict';
import { mkdtemp, readFile, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { startLogin, finishLogin, readToken, roleCredentials, LoginRequiredError, type PendingLogin } from './sso.ts';
import { OpError } from './s3-ops.ts';
import { fakeSender, awsError } from './test-sender.ts';

const tokenFile = async () => path.join(await mkdtemp(path.join(tmpdir(), 'sso-')), 'dir', 'sso-token.json');
const pending: PendingLogin = {
  clientId: 'c', clientSecret: 's', deviceCode: 'd', userCode: 'ABCD-EFGH',
  verificationUriComplete: 'https://x/?code=ABCD-EFGH', interval: 5, expiresAt: 600_000,
};
const recordSleep = () => {
  const slept: number[] = [];
  return { slept, sleep: async (ms: number) => { slept.push(ms); } };
};

test('startLogin은 클라이언트 등록 후 기기 인증을 시작해 코드와 링크를 돌려준다', async () => {
  const oidc = fakeSender({
    RegisterClientCommand: [{ clientId: 'c', clientSecret: 's' }],
    StartDeviceAuthorizationCommand: [{ deviceCode: 'd', userCode: 'ABCD-EFGH', verificationUriComplete: 'https://x/?code=ABCD-EFGH', interval: 5, expiresIn: 600 }],
  });
  const p = await startLogin(oidc, 'https://x.awsapps.com/start');
  assert.equal(p.userCode, 'ABCD-EFGH');
  assert.equal(p.interval, 5);
  assert.equal(oidc.sent[1].input.startUrl, 'https://x.awsapps.com/start');
});
test('startLogin은 시작 URL이 비어 있으면 AWS를 부르지 않고 OpError', async () => {
  const oidc = fakeSender({});
  await assert.rejects(startLogin(oidc, ''), OpError);
  assert.equal(oidc.sent.length, 0);
});
test('finishLogin은 AuthorizationPending이면 기다렸다 다시, SlowDown이면 간격 +5초, 성공하면 파일에 저장', async () => {
  const oidc = fakeSender({
    CreateTokenCommand: [awsError('AuthorizationPendingException'), awsError('SlowDownException'), { accessToken: 't', expiresIn: 28800 }],
  });
  const file = await tokenFile();
  const { slept, sleep } = recordSleep();
  const tok = await finishLogin(oidc, pending, file, sleep, () => 0);
  assert.deepEqual(slept, [5000, 10000]);
  assert.equal(tok.accessToken, 't');
  assert.deepEqual(JSON.parse(await readFile(file, 'utf8')), tok);
});
test('finishLogin은 거부·코드 만료면 OpError로 끝난다(무한 대기 없음)', async () => {
  for (const e of [awsError('AccessDeniedException'), awsError('ExpiredTokenException')]) {
    const { sleep } = recordSleep();
    await assert.rejects(finishLogin(fakeSender({ CreateTokenCommand: [e] }), pending, await tokenFile(), sleep, () => 0), OpError);
  }
  const { sleep } = recordSleep();
  const stillPending = fakeSender({ CreateTokenCommand: [awsError('AuthorizationPendingException')] });
  await assert.rejects(finishLogin(stillPending, pending, await tokenFile(), sleep, () => 600_000), OpError);
});
test('readToken은 파일이 없거나 만료면 LoginRequiredError', async () => {
  const file = await tokenFile();
  await assert.rejects(readToken(file), LoginRequiredError);
  await finishLogin(fakeSender({ CreateTokenCommand: [{ accessToken: 't', expiresIn: 60 }] }), pending, file, async () => {}, () => 0);
  await assert.rejects(readToken(file, () => 60_000), LoginRequiredError);
  assert.equal((await readToken(file, () => 59_000)).accessToken, 't');
});
test('roleCredentials는 토큰으로 GetRoleCredentials를 부르고, 만료 전엔 다시 부르지 않는다', async () => {
  const file = await tokenFile();
  await finishLogin(fakeSender({ CreateTokenCommand: [{ accessToken: 't', expiresIn: 28800 }] }), { ...pending, expiresAt: Infinity }, file, async () => {}, Date.now);
  const sso = fakeSender({
    GetRoleCredentialsCommand: [{ roleCredentials: { accessKeyId: 'a', secretAccessKey: 'b', sessionToken: 'c', expiration: Date.now() + 3_600_000 } }],
  });
  const get = roleCredentials(sso, file, { accountId: '1', roleName: 'r' });
  const first = await get();
  await get();
  assert.equal(first.accessKeyId, 'a');
  assert.deepEqual(sso.sent.map(s => s.name), ['GetRoleCredentialsCommand']);
  assert.deepEqual(sso.sent[0].input, { accessToken: 't', accountId: '1', roleName: 'r' });
});
test('roleCredentials는 SSO가 토큰을 거부하면(UnauthorizedException) LoginRequiredError', async () => {
  const file = await tokenFile();
  await finishLogin(fakeSender({ CreateTokenCommand: [{ accessToken: 't', expiresIn: 28800 }] }), { ...pending, expiresAt: Infinity }, file, async () => {}, Date.now);
  const get = roleCredentials(fakeSender({ GetRoleCredentialsCommand: [awsError('UnauthorizedException')] }), file, { accountId: '1', roleName: 'r' });
  await assert.rejects(get(), LoginRequiredError);
});
test('토큰 파일이 깨져 있어도 LoginRequiredError', async () => {
  const file = await tokenFile();
  await finishLogin(fakeSender({ CreateTokenCommand: [{ accessToken: 't', expiresIn: 60 }] }), pending, file, async () => {}, () => 0);
  await writeFile(file, '{not json');
  await assert.rejects(readToken(file), LoginRequiredError);
});
