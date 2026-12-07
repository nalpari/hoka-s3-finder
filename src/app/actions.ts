'use server';

import { GetObjectCommand, HeadObjectCommand, S3Client } from '@aws-sdk/client-s3';
import { getSignedUrl } from '@aws-sdk/s3-request-presigner';
import { SSOClient } from '@aws-sdk/client-sso';
import { SSOOIDCClient } from '@aws-sdk/client-sso-oidc';
import { CONFIG } from '@/config';
import { getBucket } from '@/lib/buckets';
import { deleteEntry, OpError, renameEntry, type S3Item, type Store } from '@/lib/s3-ops';
import { createS3Store } from '@/lib/s3-store';
import { finishLogin, roleCredentials, startLogin, TOKEN_PATH, type PendingLogin } from '@/lib/sso';
import { toFailure, type ActionFailure } from '@/lib/errors';
import { previewKind } from '@/lib/view';
import { isLocalHost } from '@/lib/local-host';
import { headers } from 'next/headers';

export type ActionResult<T> = { ok: true; data: T } | ActionFailure;
export type Preview = {
  kind: 'image' | 'text' | 'other';
  url: string;
  downloadUrl: string;
  contentType: string;
  size: number;
  lastModified: string;
  text: string | null;
};

const TEXT_BYTES = 102_400;
const URL_SECONDS = 300;

// SDK는 빈 리전이면 생성자에서 던진다. SSO 값을 받기 전에도 화면이 뜨도록 버킷 리전으로 대신한다(시작 URL이 비면 startLogin이 먼저 막는다).
const ssoRegion = CONFIG.sso.region || CONFIG.region;
const oidc = new SSOOIDCClient({ region: ssoRegion });
let client: S3Client;
let store: Store;
let pending: PendingLogin | null = null; // client secret·device code는 서버에만 둔다

// 개발 전용 시험 접속: `pnpm dev` 때 S3_FINDER_DEV_PROFILE=<~/.aws 프로필>을 주면 SSO 대신 그 프로필로 붙는다.
// 배포 앱(NODE_ENV=production)은 무시한다.
const devProfile = process.env.NODE_ENV === 'production' ? undefined : process.env.S3_FINDER_DEV_PROFILE;

// 로그인 뒤 메모리에 남은 이전 자격 증명을 버리려고 다시 만든다.
function connect() {
  client = new S3Client(devProfile
    ? { region: CONFIG.region, profile: devProfile }
    : { region: CONFIG.region, credentials: roleCredentials(new SSOClient({ region: ssoRegion }), TOKEN_PATH, CONFIG.sso) });
  store = createS3Store(client);
}
connect();

// 모든 액션이 여기를 거친다. 이 PC 주소로 들어온 요청만 받는다(DNS 리바인딩 방어).
async function run<T>(context: string, fn: () => Promise<T>): Promise<ActionResult<T>> {
  try {
    if (!isLocalHost((await headers()).get('host'))) throw new OpError('이 PC(127.0.0.1)에서 연 화면에서만 쓸 수 있습니다');
    return { ok: true, data: await fn() };
  } catch (e) {
    return toFailure(e, context);
  }
}

export async function listItems(bucket: string): Promise<ActionResult<S3Item[]>> {
  return run('목록', () => store.list(getBucket(bucket).name, ''));
}

export async function getPreview(bucket: string, key: string): Promise<ActionResult<Preview>> {
  return run(`미리보기 ${key}`, async () => {
    const Bucket = getBucket(bucket).name;
    const head = await client.send(new HeadObjectCommand({ Bucket, Key: key }));
    const fileName = key.split('/').pop()!;
    const url = await getSignedUrl(client, new GetObjectCommand({ Bucket, Key: key }), { expiresIn: URL_SECONDS });
    const downloadUrl = await getSignedUrl(client, new GetObjectCommand({
      Bucket, Key: key, ResponseContentDisposition: `attachment; filename*=UTF-8''${encodeURIComponent(fileName)}`,
    }), { expiresIn: URL_SECONDS });
    const kind = previewKind(key);
    let text: string | null = null;
    if (kind === 'text') {
      const res = await client.send(new GetObjectCommand({ Bucket, Key: key, Range: `bytes=0-${TEXT_BYTES - 1}` }));
      text = (await res.Body?.transformToString()) ?? '';
    }
    return {
      kind, url, downloadUrl, text,
      contentType: head.ContentType ?? 'application/octet-stream',
      size: head.ContentLength ?? 0,
      lastModified: head.LastModified?.toISOString() ?? '',
    };
  });
}

export async function renameAction(bucket: string, from: string, to: string): Promise<ActionResult<number>> {
  return run(`이름 바꾸기 ${from} → ${to}`, () => renameEntry(store, getBucket(bucket), from, to));
}

export async function deleteAction(bucket: string, key: string): Promise<ActionResult<number>> {
  return run(`삭제 ${key}`, () => deleteEntry(store, getBucket(bucket), key));
}

export async function startLoginAction(): Promise<ActionResult<{ userCode: string; verificationUriComplete: string }>> {
  return run('로그인', async () => {
    pending = await startLogin(oidc, CONFIG.sso.startUrl);
    return { userCode: pending.userCode, verificationUriComplete: pending.verificationUriComplete };
  });
}

export async function finishLoginAction(): Promise<ActionResult<null>> {
  return run('로그인', async () => {
    const current = pending;
    if (!current) throw new OpError('로그인을 다시 시작하세요');
    try {
      await finishLogin(oidc, current, TOKEN_PATH);
    } finally {
      pending = null;
    }
    connect();
    return null;
  });
}
