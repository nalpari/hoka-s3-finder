import { test } from 'node:test';
import assert from 'node:assert/strict';
import { exportRows, publicUrl, toCsv } from './export.ts';
import type { Entry } from './view.ts';

const it = (key: string, size = 1) => ({ key, size, lastModified: '2026-12-01T00:00:00.000Z' });
const file = (key: string): Entry => ({ kind: 'file', key, name: key, size: 1, lastModified: '' });
const folder = (key: string): Entry => ({ kind: 'folder', key, name: key, count: 0, size: 0, lastModified: '' });

test('폴더는 안의 파일로 펼치고 표식 객체는 빼며, 같은 key는 한 번만', () => {
  const items = [it('bo/'), it('bo/a.PNG', 2048), it('bo/x/readme'), it('bo2/c.png'), it('fo/b.txt')];
  const rows = exportRows(items, [folder('bo/'), file('bo/a.PNG'), file('fo/b.txt')], 'https://cdn.example');
  assert.deepEqual(rows.map(r => r[4]), ['bo/a.PNG', 'bo/x/readme', 'fo/b.txt']);
  assert.deepEqual(rows[0].slice(0, 3), ['a.PNG', 'png', '2.0 KB']);
  assert.equal(rows[1][1], '파일');
  assert.equal(rows[2][5], 'https://cdn.example/fo/b.txt');
});

test('공개 URL은 경로 조각마다 인코딩하고 / 는 그대로', () => {
  assert.equal(publicUrl('https://cdn.example', 'bo/세일 #1?.png'), 'https://cdn.example/bo/%EC%84%B8%EC%9D%BC%20%231%3F.png');
});

test('공개 URL이 없는 버킷은 빈 칸', () => {
  assert.equal(exportRows([it('a.png')], [file('a.png')])[0][5], '');
});

test('CSV: BOM, 머리글, 따옴표·쉼표 감싸기, 수식으로 시작하는 값 막기', () => {
  const csv = toCsv([['a,b', 'x"y', '=1+1', '-2', '@c', 'ok']]);
  assert.equal(csv, '﻿이름,형식,크기,수정일,Key,공개 URL\r\n"a,b","x""y",\'=1+1,\'-2,\'@c,ok\r\n');
});
