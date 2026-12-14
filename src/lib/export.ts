import { fmtDate, fmtSize, type Entry, type S3Item } from './view.ts';

// key의 '#'·'?'·공백이 URL의 프래그먼트·쿼리로 읽히지 않게 경로 조각마다 인코딩한다('/'는 그대로).
export const publicUrl = (base: string, key: string) => `${base}/${key.split('/').map(encodeURIComponent).join('/')}`;

// 체크한 항목이 가리키는 객체 key 전부(폴더는 안의 객체와 표식까지). 폴더 수와 무관하게 key마다 상위 경로만 Set에서 찾는다.
export function checkedObjectKeys(items: S3Item[], entries: Entry[]): Set<string> {
  const files = new Set(entries.filter(e => e.kind === 'file').map(e => e.key));
  const folders = new Set(entries.filter(e => e.kind === 'folder').map(e => e.key));
  const underFolder = (key: string) => {
    for (let i = key.indexOf('/'); i !== -1; i = key.indexOf('/', i + 1)) if (folders.has(key.slice(0, i + 1))) return true;
    return false;
  };
  return new Set(items.map(i => i.key).filter(k => files.has(k) || underFolder(k)));
}

// 체크한 항목을 엑셀용 행([이름, 형식, 크기, 수정일, Key, 공개 URL])으로. 폴더는 안의 파일로 펼친다(표식 객체 제외).
export function exportRows(items: S3Item[], entries: Entry[], publicBaseUrl?: string): string[][] {
  const keys = checkedObjectKeys(items, entries);
  return items
    .filter(i => !i.key.endsWith('/') && keys.has(i.key))
    .sort((a, b) => a.key.localeCompare(b.key))
    .map(i => {
      const name = i.key.slice(i.key.lastIndexOf('/') + 1);
      const dot = name.lastIndexOf('.');
      return [
        name,
        dot > 0 ? name.slice(dot + 1).toLowerCase() : '파일',
        fmtSize(i.size),
        fmtDate(i.lastModified),
        i.key,
        publicBaseUrl ? publicUrl(publicBaseUrl, i.key) : '',
      ];
    });
}

// 엑셀이 '='·'+'·'-'·'@'로 시작하는 값을 수식으로 실행하지 않게 앞에 '를 붙인다(CSV 인젝션).
const cell = (v: string) => {
  const s = /^[=+\-@\t\r]/.test(v) ? `'${v}` : v;
  return /[",\r\n]/.test(s) ? `"${s.replace(/"/g, '""')}"` : s;
};

// 엑셀에서 한글이 깨지지 않게 UTF-8 BOM을 붙인다.
export function toCsv(rows: string[][]): string {
  const head = ['이름', '형식', '크기', '수정일', 'Key', '공개 URL'];
  return '﻿' + [head, ...rows].map(r => r.map(cell).join(',') + '\r\n').join('');
}
