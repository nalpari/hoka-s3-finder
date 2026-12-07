import { test } from 'node:test';
import assert from 'node:assert/strict';
import { isLocalHost } from './local-host.ts';

test('이 PC 주소(포트 있든 없든)만 허용', () => {
  for (const host of ['127.0.0.1', '127.0.0.1:3000', '127.0.0.1:49684', 'localhost:3000', 'LOCALHOST', '[::1]:3000']) {
    assert.equal(isLocalHost(host), true, host);
  }
});
test('DNS 리바인딩으로 들어온 다른 도메인·빈 값은 거부', () => {
  for (const host of [null, '', 'evil.example', 'evil.example:3000', '127.0.0.1.evil.example', 'localhost.evil.example:3000', '192.168.0.10:3000']) {
    assert.equal(isLocalHost(host), false, String(host));
  }
});
