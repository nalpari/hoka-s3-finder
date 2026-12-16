import { test } from 'node:test';
import assert from 'node:assert/strict';
import { titleBarTheme } from './theme.ts';

test('PRD면 설정과 관계없이 제목 표시줄은 라이트', () => {
  assert.equal(titleBarTheme('dark', true, null, true), 'light');
  assert.equal(titleBarTheme('system', true, 'dark', true), 'light');
});
test('명시 테마는 그대로', () => {
  assert.equal(titleBarTheme('dark', false, 'light', false), 'dark');
  assert.equal(titleBarTheme('light', false, null, true), 'light');
});
test('처음부터 시스템이면 OS를 따르게 null', () => {
  assert.equal(titleBarTheme('system', false, null, true), null);
});
// setTheme(null)은 창을 다시 그리지 않아, 명시 값(PRD 라이트 등) 뒤에는 OS 값을 명시로 준다.
test('명시 값 뒤 시스템이면 지금 OS 값을 명시로', () => {
  assert.equal(titleBarTheme('system', false, 'light', true), 'dark');
  assert.equal(titleBarTheme('system', false, 'dark', false), 'light');
});
