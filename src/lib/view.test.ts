import { test } from 'node:test';
import assert from 'node:assert/strict';
import { folderEntries, searchEntries, sortEntries, previewKind, plannedMoves, renameProblem, fmtSize, parentOf } from './view.ts';

const it = (key: string, size = 1) => ({ key, size, lastModified: '2026-12-01T00:00:00.000Z' });

test('현재 접두어 바로 아래 폴더와 파일만, 폴더는 한 번씩', () => {
  const e = folderEntries([it('bo/a.png'), it('bo/2026/x'), it('bo/2026/y'), it('fo/z')], 'bo/');
  assert.deepEqual(e.map(x => [x.kind, x.key, x.name]), [['folder', 'bo/2026/', '2026'], ['file', 'bo/a.png', 'a.png']]);
});
test('폴더 표식 객체(key === prefix)는 행으로 나오지 않는다', () => {
  assert.deepEqual(folderEntries([it('bo/'), it('bo/a')], 'bo/').map(x => x.key), ['bo/a']);
});
test('하위 폴더의 표식 객체는 폴더 한 줄로만 (빈 폴더 포함)', () => {
  const e = folderEntries([it('bo/2026/', 0), it('bo/2026/x'), it('bo/empty/', 0)], 'bo/');
  assert.deepEqual(e.map(x => [x.kind, x.key]), [['folder', 'bo/2026/'], ['folder', 'bo/empty/']]);
});
test('검색은 대소문자 무시 부분 문자열, 전체 경로를 이름으로', () => {
  const e = searchEntries([it('bo/Banner.PNG'), it('fo/x.png'), it('bo/')], 'banner');
  assert.deepEqual(e.map(x => x.name), ['bo/Banner.PNG']);
});
test('폴더 행은 하위 전체의 개수·크기 합·최근 수정일', () => {
  const [f] = folderEntries([
    { key: 'bo/x/1', size: 10, lastModified: '2026-11-01T00:00:00.000Z' },
    { key: 'bo/x/y/2', size: 5, lastModified: '2026-11-27T00:00:00.000Z' },
  ], 'bo/');
  assert.deepEqual(f, { kind: 'folder', key: 'bo/x/', name: 'x', count: 2, size: 15, lastModified: '2026-11-27T00:00:00.000Z' });
});
test('정렬: 폴더 먼저, 그다음 기준', () => {
  const e = sortEntries([
    { kind: 'file', key: 'b', name: 'b', size: 5, lastModified: '' },
    { kind: 'folder', key: 'z/', name: 'z', count: 1, size: 1, lastModified: '' },
    { kind: 'file', key: 'a', name: 'a', size: 9, lastModified: '' },
  ], 'size', 'desc');
  assert.deepEqual(e.map(x => x.key), ['z/', 'a', 'b']);
});
test('plannedMoves: 폴더는 하위 전체, 파일은 하나', () => {
  const items = [it('a/1'), it('a/c/2'), it('ab/3')];
  const folder = folderEntries(items, '')[0]; // a/
  assert.deepEqual(plannedMoves(items, folder, 'z/'), [['a/1', 'z/1'], ['a/c/2', 'z/c/2']]);
});
test('renameProblem: 서버와 같은 거부 규칙, 문제 없으면 빈 문자열', () => {
  const items = [it('a/1'), it('b/1'), it('x.png')];
  const folder = folderEntries(items, '').find(e => e.key === 'a/')!;
  const file = folderEntries(items, '').find(e => e.key === 'x.png')!;
  assert.equal(renameProblem(items, folder, 'z/'), '');
  for (const to of ['', '/z/', 'a/', 'z', 'a/b/', 'b/']) assert.notEqual(renameProblem(items, folder, to), '');
  assert.notEqual(renameProblem(items, file, 'y/'), '');
});
test('previewKind', () => {
  assert.equal(previewKind('a/B.JPG'), 'image');
  assert.equal(previewKind('a/x.svg'), 'text');
  assert.equal(previewKind('a/x.pdf'), 'other');
  assert.equal(previewKind('a/noext'), 'other');
});
test('fmtSize는 시안과 같은 단위 표기', () => {
  assert.equal(fmtSize(6), '6 B');
  assert.equal(fmtSize(178951), '174.8 KB');
  assert.equal(fmtSize(2.4e6), '2.3 MB');
});
test('parentOf는 파일·폴더 key의 상위 접두어', () => {
  assert.equal(parentOf('bo/2026/x.png'), 'bo/2026/');
  assert.equal(parentOf('bo/2026/'), 'bo/');
  assert.equal(parentOf('hello.txt'), '');
  assert.equal(parentOf('bo/'), '');
});
