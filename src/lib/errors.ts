import { OpError } from './s3-ops.ts';

export type ActionFailure = { ok: false; message: string; auth: boolean };

const LOGIN_REQUIRED = ['LoginRequiredError', 'UnauthorizedException', 'ExpiredToken', 'ExpiredTokenException'];

// 서버 액션의 예외를 화면에 보여 줄 실패 값으로. 프로덕션에서 던진 오류는 메시지가 가려져 직접 바꾼다.
export function toFailure(e: unknown, context: string): ActionFailure {
  if (e instanceof OpError) return { ok: false, message: e.message, auth: false };
  const name = (e as Error)?.name ?? 'Error';
  if (LOGIN_REQUIRED.includes(name)) {
    return { ok: false, message: 'AWS 로그인이 없거나 만료됐습니다. 로그인을 누르세요', auth: true };
  }
  if (name === 'AccessDenied') return { ok: false, message: `${context}: 권한이 없습니다 (AccessDenied)`, auth: false };
  return { ok: false, message: `${context}: ${name}: ${(e as Error)?.message ?? String(e)}`, auth: false };
}
