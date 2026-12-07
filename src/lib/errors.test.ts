import { test } from 'node:test';
import assert from 'node:assert/strict';
import { toFailure } from './errors.ts';
import { OpError } from './s3-ops.ts';

test('OpError는 메시지 그대로, auth false', () => {
  assert.deepEqual(toFailure(new OpError('이미 있는 key입니다: x'), '이름 바꾸기 a → x'),
    { ok: false, message: '이미 있는 key입니다: x', auth: false });
});
test('로그인 필요·자격 증명 오류는 auth true와 로그인 안내', () => {
  for (const name of ['LoginRequiredError', 'UnauthorizedException', 'ExpiredToken', 'ExpiredTokenException']) {
    const e = Object.assign(new Error('x'), { name });
    const f = toFailure(e, '목록');
    assert.equal(f.auth, true);
    assert.match(f.message, /로그인/);
  }
});
test('AccessDenied는 작업과 key를 함께', () => {
  const e = Object.assign(new Error('denied'), { name: 'AccessDenied' });
  assert.equal(toFailure(e, '삭제 bo/x.png').message, '삭제 bo/x.png: 권한이 없습니다 (AccessDenied)');
});
test('그 밖의 오류는 작업: 이름: 메시지', () => {
  assert.equal(toFailure(new TypeError('boom'), '목록').message, '목록: TypeError: boom');
});
