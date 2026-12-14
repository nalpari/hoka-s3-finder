import { Channel, invoke, isTauri } from '@tauri-apps/api/core';
import type { Bucket } from '@/lib/buckets';
import type { S3Item } from '@/lib/view';

export type ActionResult<T> = { ok: true; data: T } | { ok: false; message: string; auth: boolean };
export type Preview = {
  kind: 'image' | 'text' | 'other';
  url: string;
  contentType: string;
  size: number;
  lastModified: string;
  text: string | null;
};

// 명령은 실패도 값으로 돌려주지만, IPC 자체가 거부되면 같은 모양으로 바꿔 준다.
async function call<T>(cmd: string, args?: Record<string, unknown>): Promise<ActionResult<T>> {
  // 브라우저(pnpm dev 주소)로 열면 S3를 다루는 Rust 쪽이 없다.
  if (!isTauri()) return { ok: false, message: '데스크톱 앱에서만 쓸 수 있습니다. 설치한 HOKA S3 Finder 앱으로 여세요.', auth: false };
  try {
    return await invoke<ActionResult<T>>(cmd, args);
  } catch (e) {
    return { ok: false, message: String(e), auth: false };
  }
}

export const listItems = (bucket: string) => call<S3Item[]>('list_items', { bucket });
export const getPreview = (bucket: string, key: string) => call<Preview>('get_preview', { bucket, key });
export const renameAction = (bucket: string, from: string, to: string) => call<number>('rename_entry', { bucket, from, to });
export const deleteManyAction = (bucket: string, keys: string[], expected: string[]) => call<number>('delete_entries', { bucket, keys, expected });
export const startLoginAction = () => call<{ userCode: string; verificationUriComplete: string }>('start_login');
export const finishLoginAction = () => call<null>('finish_login');
export const logoutAction = () => call<null>('logout');
export const keyLoginAction = (accessKeyId: string, secretAccessKey: string) => call<null>('key_login', { accessKeyId, secretAccessKey });
// 새 버전이 있으면 { version }, 최신이면 null
export const checkUpdateAction = () => call<{ version: string } | null>('check_update');
// 성공하면 앱이 다시 시작돼 돌아오지 않는다. onProgress는 받은 비율(0~100)
export function installUpdateAction(onProgress: (percent: number) => void) {
  const progress = new Channel<number>();
  progress.onmessage = onProgress;
  return call<null>('install_update', { progress });
}
// SSO면 null, 액세스 키면 키 ID 끝 4자리와 그 키로 찾은 버킷
export type KeyAccount = { tail: string; buckets: Bucket[] };
export const keyAccountAction = () => call<KeyAccount | null>('key_account');
export const saveCsvAction = (path: string, contents: string) => call<null>('save_csv', { path, contents });
export const createFolderAction = (bucket: string, prefix: string, name: string) => call<string>('create_folder', { bucket, prefix, name });
// 끌어다 놓은 파일마다 올라갈 key. 모두 검사를 통과해야 돌아온다.
export type UploadPlan = { path: string; name: string; size: number; key: string };
export const prepareUploadAction = (bucket: string, prefix: string, paths: string[]) => call<UploadPlan[]>('prepare_upload', { bucket, prefix, paths });
export const uploadFileAction = (bucket: string, key: string, path: string) => call<null>('upload_file', { bucket, key, path });
export const downloadAction = (bucket: string, key: string, path: string) => call<null>('download_object', { bucket, key, path });
