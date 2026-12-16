'use client';

import { useEffect, useRef, useState, type ReactNode } from 'react';
import { CONFIG } from '@/config';
import type { Bucket } from '@/lib/buckets';
import { fmtDate, fmtSize, folderEntries, parentOf, previewKind, searchEntries, sortEntries, type Entry, type S3Item, type SortKey } from '@/lib/view';
import { save } from '@tauri-apps/plugin-dialog';
import { checkedObjectKeys, exportRows, toCsv } from '@/lib/export';
import { keyAccountAction, listItems, prepareUploadAction, saveCsvAction, uploadFileAction, type KeyAccount } from './actions';
import { DetailPanel, SelectionPanel } from './detail-panel';
import { DeleteDialog, DeleteManyDialog, NewFolderDialog, RenameDialog } from './entry-dialogs';
import { DropOverlay, UploadPanel, useFileDrop, type UploadRow } from './upload';
import { ImageViewer } from './viewer';
import { LoginForm } from './login';
import { SettingsDialog } from './settings-dialog';
import { applyTheme, savedTheme, toggleTheme } from '@/lib/theme';

// 화면 기준: docs/design/s3-explorer.html (마크업·클래스 이름을 그대로 쓴다)

type ViewState = 'loading' | 'ok' | 'auth';
type Sort = { by: SortKey; dir: 'asc' | 'desc' };

const line = { fill: 'none', stroke: 'currentColor', strokeWidth: 1.5, 'aria-hidden': true } as const;
const ICON = {
  folder: <svg viewBox="0 0 16 16" {...line}><path d="M1.75 4.25v8c0 .55.45 1 1 1h10.5c.55 0 1-.45 1-1v-6.5c0-.55-.45-1-1-1H8L6.5 3.25H2.75c-.55 0-1 .45-1 1z" /></svg>,
  image: <svg viewBox="0 0 16 16" {...line}><rect x="2" y="2.5" width="12" height="11" rx="1.5" /><circle cx="6" cy="6.5" r="1.2" /><path d="m2.5 12 3.5-3.5 2.5 2.5 2-2 3 3" /></svg>,
  text: <svg viewBox="0 0 16 16" {...line}><path d="M3.5 1.75h6l3 3v9.5h-9z" /><path d="M9.5 1.75v3h3M5.75 8h4.5M5.75 10.5h4.5" /></svg>,
  other: <svg viewBox="0 0 16 16" {...line}><path d="M3.5 1.75h6l3 3v9.5h-9z" /><path d="M9.5 1.75v3h3" /></svg>,
  lock: <svg viewBox="0 0 12 12" {...line} strokeWidth={1.3}><rect x="2" y="5.5" width="8" height="5" rx="1" /><path d="M4 5.5V4a2 2 0 0 1 4 0v1.5" /></svg>,
  pen: <svg viewBox="0 0 12 12" {...line} strokeWidth={1.3}><path d="M8 1.8 10.2 4 4.2 10H2V7.8z" /></svg>,
  search: <svg viewBox="0 0 16 16" {...line}><circle cx="7" cy="7" r="5" /><path d="m11 11 3.5 3.5" /></svg>,
  refresh: <svg viewBox="0 0 16 16" {...line}><path d="M13.5 8a5.5 5.5 0 1 1-1.6-3.9M13.5 2v3.5H10" /></svg>,
  warning: <svg viewBox="0 0 16 16" {...line}><path d="M8 1.8 15 14H1z" /><path d="M8 6v3.5M8 11.6v.4" /></svg>,
  newFolder: <svg viewBox="0 0 16 16" {...line}><path d="M1.75 4.25v8c0 .55.45 1 1 1h10.5c.55 0 1-.45 1-1v-6.5c0-.55-.45-1-1-1H8L6.5 3.25H2.75c-.55 0-1 .45-1 1z" /><path d="M8 7v4M6 9h4" /></svg>,
  // 톱니바퀴(lucide settings, ISC). 24 격자라 선 굵기를 키워 16px에서 다른 아이콘(1.5px)과 맞춘다.
  // 해·달(lucide sun·moon, ISC). 둘 다 그리고 CSS가 지금 테마에 맞는 쪽만 보인다.
  sun: <svg className="sun" viewBox="0 0 24 24" {...line} strokeWidth={2.25}><circle cx="12" cy="12" r="4" /><path d="M12 2v2M12 20v2M4.93 4.93l1.41 1.41M17.66 17.66l1.41 1.41M2 12h2M20 12h2M6.34 17.66l-1.41 1.41M19.07 4.93l-1.41 1.41" /></svg>,
  moon: <svg className="moon" viewBox="0 0 24 24" {...line} strokeWidth={2.25}><path d="M12 3a6 6 0 0 0 9 9 9 9 0 1 1-9-9Z" /></svg>,
  settings: <svg viewBox="0 0 24 24" {...line} strokeWidth={2.25}><path d="M12.22 2h-.44a2 2 0 0 0-2 2v.18a2 2 0 0 1-1 1.73l-.43.25a2 2 0 0 1-2 0l-.15-.08a2 2 0 0 0-2.73.73l-.22.38a2 2 0 0 0 .73 2.73l.15.1a2 2 0 0 1 1 1.72v.51a2 2 0 0 1-1 1.74l-.15.09a2 2 0 0 0-.73 2.73l.22.38a2 2 0 0 0 2.73.73l.15-.08a2 2 0 0 1 2 0l.43.25a2 2 0 0 1 1 1.73V20a2 2 0 0 0 2 2h.44a2 2 0 0 0 2-2v-.18a2 2 0 0 1 1-1.73l.43-.25a2 2 0 0 1 2 0l.15.08a2 2 0 0 0 2.73-.73l.22-.39a2 2 0 0 0-.73-2.73l-.15-.08a2 2 0 0 1-1-1.74v-.5a2 2 0 0 1 1-1.74l.15-.09a2 2 0 0 0 .73-2.73l-.22-.38a2 2 0 0 0-2.73-.73l-.15.08a2 2 0 0 1-2 0l-.43-.25a2 2 0 0 1-1-1.73V4a2 2 0 0 0-2-2z" /><circle cx="12" cy="12" r="3" /></svg>,
};
const sortIcon = (dir: Sort['dir']) => (
  <svg viewBox="0 0 12 12" {...line}><path d={dir === 'asc' ? 'M3 7.5 6 4.5l3 3' : 'M3 4.5 6 7.5l3-3'} /></svg>
);

// 고른 버킷이 지금 목록에 없으면(로그인 방식이 바뀐 경우) 첫 버킷
const pickBucket = (list: readonly Bucket[], name: string | null) => list.find(b => b.name === name) ?? list[0];

export default function Explorer() {
  const [picked, setPicked] = useState<string | null>(null);
  // SSO 환경(QD·PRD). 저장하지 않아 켤 때는 늘 첫 환경(QD)이다.
  const [envIndex, setEnvIndex] = useState(0);
  const [account, setAccount] = useState<KeyAccount | null>(null);
  // 키 로그인인지 처음 확인하기 전에는 환경 전환을 보이지 않는다(키 사용자에게 잠깐 보이지 않게).
  const [accountChecked, setAccountChecked] = useState(false);
  const [items, setItems] = useState<S3Item[]>([]);
  const [view, setView] = useState<ViewState>('loading');
  const [reload, setReload] = useState(0);
  const [error, setError] = useState<string | null>(null);
  const [prefix, setPrefix] = useState('');
  const [queryInput, setQueryInput] = useState('');
  const [sort, setSort] = useState<Sort>({ by: 'name', dir: 'asc' });
  const [selected, setSelected] = useState<string | null>(null);
  const [showDetail, setShowDetail] = useState(false);
  const [dialog, setDialog] = useState<{ kind: 'rename'; entry: Entry } | { kind: 'delete'; entry: Entry; keys: string[] } | { kind: 'delete-many'; entries: Entry[]; keys: string[] } | { kind: 'new-folder' } | null>(null);
  const [checks, setChecks] = useState<{ view: string; keys: ReadonlySet<string> }>({ view: '', keys: new Set() });
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [viewer, setViewer] = useState<{ keys: string[]; start: string } | null>(null);
  const [dropHover, setDropHover] = useState<number | null>(null);
  const [uploads, setUploads] = useState<UploadRow[] | null>(null);
  const [uploading, setUploading] = useState(false);
  // 이번에 올리거나 만든 것(버킷\nkey). 저장하지 않아 앱을 다시 켜면 사라진다.
  const [fresh, setFresh] = useState<ReadonlySet<string>>(new Set());
  const [toast, setToast] = useState({ text: '', show: false });
  const toastTimer = useRef<ReturnType<typeof setTimeout>>(undefined);
  const searchRef = useRef<HTMLInputElement>(null);
  const shownView = useRef(''); // 지금 보이는 버킷·폴더·검색어. 늦게 끝난 업로드가 보던 화면을 바꾸지 않게 비교한다
  const query = queryInput.trim();
  // 액세스 키면 그 키로 찾은 버킷, SSO면 고른 환경의 config.json 버킷
  const env = CONFIG.envs[envIndex];
  const buckets = account?.buckets ?? env.buckets;
  const prd = !account && env.name === 'PRD';
  const bucket = pickBucket(buckets, picked);

  // 버킷 목록을 먼저 읽고(키 로그인이면 키로 매번 새로) 그 버킷의 파일 목록을 읽는다.
  useEffect(() => {
    let cancelled = false;
    (async () => {
      const acc = await keyAccountAction();
      if (cancelled) return;
      setAccountChecked(true);
      if (acc.ok) setAccount(acc.data);
      const r = acc.ok ? await listItems(pickBucket(acc.data?.buckets ?? CONFIG.envs[envIndex].buckets, picked).name) : acc;
      if (cancelled) return;
      if (r.ok) {
        setItems(r.data);
        setView('ok');
      } else if (r.auth) {
        setItems([]);
        setView('auth');
      } else {
        // 고른 버킷이 목록에서 빠져 다른 버킷으로 바뀌었을 수 있으니, 예전 버킷의 파일을 남기지 않는다.
        setItems([]);
        setError(r.message);
        setView('ok');
      }
    })();
    return () => { cancelled = true; };
  }, [picked, reload, envIndex]);

  useEffect(() => {
    const onKey = (ev: KeyboardEvent) => {
      if (ev.key === '/' && document.activeElement?.tagName !== 'INPUT') {
        ev.preventDefault();
        searchRef.current?.focus();
      }
    };
    document.addEventListener('keydown', onKey);
    return () => document.removeEventListener('keydown', onKey);
  }, []);

  // 화면 색은 layout의 부트 스크립트가 이미 넣었고, 여기서는 창 제목 표시줄 테마를 맞춘다.
  // PRD면 data-env로 PRD 색을 덮는다(applyTheme이 보고 제목 표시줄을 라이트로 둔다).
  useEffect(() => {
    if (prd) document.documentElement.dataset.env = 'prd';
    else delete document.documentElement.dataset.env;
    applyTheme(savedTheme());
  }, [prd]);

  // 좁은 화면에서 목록 ↔ 상세 전환(시안 CSS가 body.show-detail을 본다)
  useEffect(() => { document.body.classList.toggle('show-detail', showDetail); }, [showDetail]);

  const refresh = () => {
    setView('loading');
    setReload(n => n + 1);
  };
  const showToast = (text: string) => {
    setToast({ text, show: true });
    clearTimeout(toastTimer.current);
    toastTimer.current = setTimeout(() => setToast(t => ({ ...t, show: false })), 2200);
  };
  const enter = (key: string) => {
    setPrefix(key);
    setQueryInput('');
    setSelected(null);
  };
  const openRow = (key: string) => {
    if (key.endsWith('/') && selected === key) enter(key);
    else {
      setSelected(key);
      setShowDetail(true);
    }
  };
  const changeBucket = (name: string) => {
    setPicked(name);
    setError(null);
    setPrefix('');
    setQueryInput('');
    setSelected(null);
    setItems([]);
    setView('loading');
  };
  const sortBy = (by: SortKey) => setSort(s => ({ by, dir: s.by === by && s.dir === 'asc' ? 'desc' : 'asc' }));

  const entries = view === 'ok' ? sortEntries(query ? searchEntries(items, query) : folderEntries(items, prefix), sort.by, sort.dir) : [];
  const selectedEntry = view === 'ok' && selected ? folderEntries(items, parentOf(selected)).find(e => e.key === selected) ?? null : null;

  // 폴더·버킷·검색어를 바꾸거나 새로고침하면 선택을 비운다. 숨기기만 하면 같은 화면으로 돌아왔을 때 예전 선택이 되살아난다.
  const checkView = `${bucket.name}\n${prefix}\n${query}\n${reload}`;
  if (checks.view !== checkView) setChecks({ view: checkView, keys: new Set() });
  const checkedEntries = checks.view === checkView ? entries.filter(e => checks.keys.has(e.key)) : [];
  const setChecked = (keys: string[]) => setChecks({ view: checkView, keys: new Set(keys) });
  const toggleCheck = (key: string) => {
    const keys = checkedEntries.map(e => e.key);
    setChecked(keys.includes(key) ? keys.filter(k => k !== key) : [...keys, key]);
  };
  // 체크한 항목(폴더는 안의 파일까지)을 엑셀에서 바로 열리는 CSV로 저장한다.
  async function exportChecked() {
    const rows = exportRows(items, checkedEntries, bucket.publicBaseUrl);
    if (rows.length === 0) return showToast('고른 항목에 파일이 없습니다');
    try {
      const path = await save({ defaultPath: `${bucket.name}-${fmtDate(new Date().toISOString()).slice(0, 10)}.csv`, filters: [{ name: 'CSV (엑셀)', extensions: ['csv'] }] });
      if (!path) return;
      const r = await saveCsvAction(path, toCsv(rows));
      showToast(r.ok ? `엑셀(CSV)로 저장했습니다: 파일 ${rows.length}개` : r.message);
    } catch (e) {
      showToast(String(e));
    }
  }
  // 붙여넣을 곳(메신저·엑셀)에서 한 줄에 하나씩 보이게 줄바꿈으로 잇는다.
  function copyCheckedUrls() {
    const urls = exportRows(items, checkedEntries, bucket.publicBaseUrl).map(r => r[5]);
    if (urls.length === 0) return showToast('고른 항목에 파일이 없습니다');
    navigator.clipboard.writeText(urls.join('\n'))
      .then(() => showToast(`공개 URL ${urls.length}개를 복사했습니다`), e => showToast(String(e)));
  }
  const allChecked = entries.length > 0 && checkedEntries.length === entries.length;

  useEffect(() => { shownView.current = `${bucket.name}\n${prefix}\n${query}`; });

  const isFresh = (key: string) => fresh.has(`${bucket.name}\n${key}`);
  const markFresh = (bucketName: string, keys: string[]) => setFresh(f => new Set([...f, ...keys.map(k => `${bucketName}\n${k}`)]));

  // 끌어다 놓기: 창이 떠 있으면 무시하고, 올릴 수 없는 상황이면 막는 이유를 보여 준다.
  const modalOpen = dialog !== null || settingsOpen || viewer !== null;
  const dropBlock = view === 'auth' ? '로그인한 뒤 올릴 수 있습니다'
    : !bucket.writable ? '읽기 전용 버킷이라 올릴 수 없습니다'
    : view === 'loading' ? '목록을 불러온 뒤 올릴 수 있습니다'
    : query ? '검색 중에는 올릴 수 없습니다. 검색어를 지우세요'
    : uploading ? '올리는 중입니다. 끝난 뒤 다시 놓아 주세요'
    : null;
  // 모두 검사한 뒤 하나씩 올린다. 하나가 실패해도 나머지는 계속 올리고 끝에 결과를 남긴다.
  async function uploadFiles(paths: string[]) {
    const target = bucket.name;
    const startView = `${bucket.name}\n${prefix}\n${query}`;
    setUploading(true);
    const plan = await prepareUploadAction(target, prefix, paths);
    if (!plan.ok) {
      setUploading(false);
      setError(plan.message);
      return;
    }
    let rows: UploadRow[] = plan.data.map(p => ({ name: p.name, key: p.key, state: 'wait' }));
    const update = (i: number, row: Partial<UploadRow>) => setUploads(rows = rows.map((r, j) => (j === i ? { ...r, ...row } : r)));
    setUploads(rows);
    for (const [i, p] of plan.data.entries()) {
      update(i, { state: 'up' });
      const r = await uploadFileAction(target, p.key, p.path);
      update(i, r.ok ? { state: 'done' } : { state: 'fail', message: r.message });
    }
    const done = rows.filter(r => r.state === 'done').map(r => r.key);
    markFresh(target, done);
    setUploading(false);
    if (done.length === rows.length) {
      setUploads(null);
      showToast(`올렸습니다: 파일 ${done.length}개`);
    }
    // 올리는 사이 다른 폴더로 갔으면 그 화면의 선택은 건드리지 않는다(NEW 표시만 남는다).
    if (done[0] && shownView.current === startView) {
      setSelected(done[0]);
      setShowDetail(true);
    }
    refresh();
  }
  useFileDrop(
    count => setDropHover(modalOpen ? null : count),
    paths => {
      if (modalOpen) return;
      if (dropBlock) showToast(dropBlock);
      else void uploadFiles(paths);
    },
  );

  const who = account
    ? `액세스 키 ····${account.tail} · ${bucket.region ?? CONFIG.region}`
    : `${env.accountId} · ${CONFIG.sso.roleName} · ${CONFIG.region}`;

  const parts = prefix.split('/').filter(Boolean);
  const crumbs: ReactNode[] = [<button key="root" type="button" onClick={() => enter('')}>{bucket.name}</button>];
  parts.forEach((part, i) => {
    const to = parts.slice(0, i + 1).join('/') + '/';
    crumbs.push(<span key={`s${i}`} className="sep">/</span>);
    crumbs.push(i === parts.length - 1
      ? <span key={to} className="here">{part}</span>
      : <button key={to} type="button" onClick={() => enter(to)}>{part}</button>);
  });
  if (parts.length) crumbs.push(<span key="end" className="sep">/</span>);

  const files = entries.filter(e => e.kind === 'file');
  const summary = query
    ? <><span>{bucket.name} 전체에서 {entries.length}개 찾음</span><span><button className="btn ghost" type="button" style={{ height: 24, padding: '0 6px' }} onClick={() => setQueryInput('')}>검색 지우기</button></span></>
    : view === 'ok'
      ? <><span>폴더 {entries.length - files.length}개</span><span>파일 {files.length}개, {fmtSize(files.reduce((a, b) => a + b.size, 0))}</span><span>버킷 전체 {items.length}개</span></>
      : <span>—</span>;

  const head = (by: SortKey, label: string, right = false) => {
    const on = sort.by === by;
    return (
      <th className={right ? 'r' : undefined} aria-sort={on ? (sort.dir === 'asc' ? 'ascending' : 'descending') : undefined}>
        <button type="button" onClick={() => sortBy(by)}>{label}{on && sortIcon(sort.dir)}</button>
      </th>
    );
  };

  let rows: ReactNode;
  if (view === 'loading') {
    rows = <>
      {Array.from({ length: 9 }, (_, i) => (
        <tr key={i} className="skeleton" aria-hidden="true">
          <td className="check" />
          <td><span style={{ width: `${40 + (i * 17) % 45}%` }} /></td>
          <td className="r"><span style={{ width: 56, marginLeft: 'auto' }} /></td>
          <td className="r"><span style={{ width: 120, marginLeft: 'auto' }} /></td>
        </tr>
      ))}
      <tr className="sr"><td>목록을 불러오는 중</td></tr>
    </>;
  } else if (view === 'auth') {
    rows = <tr className="empty-row"><td colSpan={4}><strong>로그인되어 있지 않아 표시할 파일이 없습니다</strong>위에서 로그인하면 파일 목록을 불러옵니다.</td></tr>;
  } else if (entries.length === 0) {
    rows = query
      ? <tr className="empty-row"><td colSpan={4}><strong>‘{query}’ 가 들어간 key 가 없습니다</strong>대소문자는 구분하지 않습니다. 경로의 일부(예: main-display, 2026/11)로도 찾을 수 있습니다.</td></tr>
      : <tr className="empty-row"><td colSpan={4}><strong>이 폴더는 비어 있습니다</strong>상위 폴더로 돌아가세요.</td></tr>;
  } else {
    rows = entries.map(e => {
      const isFolder = e.kind === 'folder';
      const cut = e.name.lastIndexOf('/') + 1;
      const label = query
        ? <><span className="dir">{e.name.slice(0, cut)}</span>{e.name.slice(cut)}</>
        : e.name + (isFolder ? '/' : '');
      return (
        <tr key={e.key} className={isFolder ? 'is-folder' : undefined} aria-selected={e.key === selected} tabIndex={0}
          onClick={() => openRow(e.key)}
          onDoubleClick={() => { if (isFolder) enter(e.key); }}
          onKeyDown={ev => { if (ev.key === 'Enter') openRow(e.key); }}>
          {/* 체크는 행 열기(상세·폴더 들어가기)와 따로 동작한다. */}
          <td className="check" onClick={ev => ev.stopPropagation()} onDoubleClick={ev => ev.stopPropagation()}>
            <label>
              <input type="checkbox" aria-label={`${e.name} 선택`} checked={checks.view === checkView && checks.keys.has(e.key)}
                onChange={() => toggleCheck(e.key)} onKeyDown={ev => ev.stopPropagation()} />
            </label>
          </td>
          <td><div className="name">{isFolder ? ICON.folder : ICON[previewKind(e.key)]}<span title={e.key}>{label}</span>{isFresh(e.key) && <em className="new">NEW</em>}</div></td>
          <td className="r">{fmtSize(e.size)}</td>
          <td className="r date">{fmtDate(e.lastModified)}</td>
        </tr>
      );
    });
  }

  return (
    <div className="app" data-state={view}>
      <header className="bar">
        <div className="brand">
          <svg className="mark" viewBox="0 0 22 22" aria-hidden="true">
            <rect x="1" y="3" width="20" height="16" rx="4" fill="#1b6c80" />
            <path d="M6 9h10M6 13h6" stroke="#fff" strokeWidth="2" strokeLinecap="round" />
          </svg>
          <b>HOKA S3 Finder</b>
          {accountChecked && !account && (
            <div className="env-switch" role="group" aria-label="환경" title={uploading ? '파일을 올리는 중에는 환경을 바꿀 수 없습니다' : undefined}>
              {CONFIG.envs.map((e, i) => (
                <button key={e.name} type="button" aria-pressed={i === envIndex} disabled={uploading}
                  onClick={() => { if (i !== envIndex) { setEnvIndex(i); changeBucket(e.buckets[0].name); } }}>{e.name}</button>
              ))}
            </div>
          )}
          <div className="bucket">
            <label className="sr" htmlFor="bucket">버킷</label>
            <select id="bucket" value={bucket.name} onChange={ev => changeBucket(ev.target.value)}>
              {buckets.map(b => <option key={b.name}>{b.name}</option>)}
            </select>
            <span className="pill">{account ? <>{ICON.pen}IAM 권한에 따름</> : bucket.writable ? <>{ICON.pen}쓰기 가능</> : <>{ICON.lock}읽기 전용</>}</span>
          </div>
        </div>
        <div className="search">
          {ICON.search}
          <label className="sr" htmlFor="q">버킷 전체에서 파일 찾기</label>
          <input id="q" ref={searchRef} type="search" placeholder="버킷 전체에서 파일 이름이나 경로로 찾기" autoComplete="off"
            value={queryInput} onChange={ev => setQueryInput(ev.target.value)} />
          <kbd>/</kbd>
        </div>
        <div className="bar-end">
          <span className="who">{who}</span>
          {!prd && <button className="btn ghost icon-btn theme-btn" type="button" aria-label="라이트·다크 전환" title="라이트·다크 전환" onClick={toggleTheme}>{ICON.sun}{ICON.moon}</button>}
          <button className="btn ghost icon-btn" type="button" aria-label="설정" title="설정" onClick={() => setSettingsOpen(true)}>{ICON.settings}</button>
        </div>
      </header>

      <main className="sheet">
        {view === 'auth' && (
          <div className="banner" role="alert">
            {ICON.warning}
            <LoginForm prompt="AWS 로그인이 없거나 만료됐습니다." onLoggedIn={refresh} />
          </div>
        )}
        {error && (
          <div className="banner error" role="alert">
            {ICON.warning}
            <p>{error}</p>
            <button className="btn ghost" type="button" onClick={() => setError(null)}>닫기</button>
          </div>
        )}
        <div className="titlerow">
          <div>
            <h1 className="crumbs">{query ? <span className="here">‘{query}’</span> : crumbs}</h1>
            <p className="summary num">{summary}</p>
          </div>
          <div className="actions">
            {/* 좁은 화면은 작업 패널이 목록에 가려 따로 연다(넓은 화면에서는 CSS가 숨긴다). */}
            {checkedEntries.length > 0 && (
              <button className="btn selection-open" type="button" onClick={() => setShowDetail(true)}>선택 {checkedEntries.length}개 작업</button>
            )}
            {bucket.writable && (
              <button className="btn" type="button" disabled={view !== 'ok' || query !== ''} title={query ? '검색 중에는 만들 수 없습니다' : undefined}
                onClick={() => setDialog({ kind: 'new-folder' })}>{ICON.newFolder}새 폴더</button>
            )}
            <button className="btn" type="button" onClick={refresh}>{ICON.refresh}새로고침</button>
          </div>
        </div>
        <div className="split">
          <section className="list" aria-label="파일 목록">
            <table>
              <colgroup><col className="c-check" /><col /><col className="c-size" /><col className="c-date" /></colgroup>
              <thead><tr>
                <th className="check">
                  <label>
                    <input type="checkbox" aria-label="모두 선택" disabled={entries.length === 0} checked={allChecked}
                      ref={el => { if (el) el.indeterminate = checkedEntries.length > 0 && !allChecked; }}
                      onChange={() => setChecked(allChecked ? [] : entries.map(e => e.key))} />
                    <span>모두 선택</span>
                  </label>
                </th>
                {head('name', '이름')}{head('size', '크기', true)}{head('lastModified', '수정일', true)}
              </tr></thead>
              <tbody>{rows}</tbody>
            </table>
          </section>
          <aside className="detail" aria-label="선택한 항목">
            {view === 'ok' && checkedEntries.length > 0 && (
              <SelectionPanel entries={checkedEntries} writable={bucket.writable === true} onClear={() => { setChecked([]); setShowDetail(false); }} onExport={exportChecked}
                onCopyUrls={bucket.publicBaseUrl ? copyCheckedUrls : undefined}
                onDelete={() => setDialog({ kind: 'delete-many', entries: checkedEntries, keys: [...checkedObjectKeys(items, checkedEntries)] })} onBack={() => setShowDetail(false)} />
            )}
            {view === 'ok' && checkedEntries.length === 0 && (
              <DetailPanel
                bucket={bucket}
                entry={selectedEntry}
                searching={query !== ''}
                onOpenFolder={enter}
                onRename={() => { if (selectedEntry) setDialog({ kind: 'rename', entry: selectedEntry }); }}
                onDelete={() => { if (selectedEntry) setDialog({ kind: 'delete', entry: selectedEntry, keys: [...checkedObjectKeys(items, [selectedEntry])] }); }}
                onBack={() => setShowDetail(false)}
                onToast={showToast}
                onView={key => setViewer({ keys: entries.filter(e => e.kind === 'file' && previewKind(e.key) === 'image').map(e => e.key), start: key })}
              />
            )}
          </aside>
        </div>
      </main>

      {dialog?.kind === 'rename' && (
        <RenameDialog bucket={bucket} items={items} entry={dialog.entry} onClose={() => setDialog(null)}
          onDone={(to, moved) => {
            setDialog(null);
            showToast(`이름을 바꿨습니다: 객체 ${moved}개`);
            setSelected(to);
            if (!query) setPrefix(parentOf(to));
            refresh();
          }} />
      )}
      {dialog?.kind === 'delete' && (
        <DeleteDialog bucket={bucket} entry={dialog.entry} expected={dialog.keys} onClose={() => setDialog(null)}
          onDone={removed => {
            setDialog(null);
            showToast(`삭제했습니다: 객체 ${removed}개`);
            setSelected(null);
            setShowDetail(false);
            refresh();
          }} />
      )}
      {dialog?.kind === 'delete-many' && (
        <DeleteManyDialog bucket={bucket} entries={dialog.entries} expected={dialog.keys} onClose={() => setDialog(null)}
          onFailed={message => {
            // 일부가 지워졌을 수 있어 이 창의 항목으로 다시 시도하면 '없는 key'에 걸린다. 새 목록에서 다시 고르게 한다.
            setDialog(null);
            setError(message);
            setShowDetail(false);
            refresh();
          }}
          onDone={removed => {
            setDialog(null);
            showToast(`삭제했습니다: 객체 ${removed}개`);
            setSelected(null);
            setShowDetail(false);
            refresh();
          }} />
      )}

      {dialog?.kind === 'new-folder' && (
        <NewFolderDialog bucket={bucket} prefix={prefix} entries={entries} onClose={() => setDialog(null)}
          onDone={key => {
            setDialog(null);
            showToast('폴더를 만들었습니다');
            markFresh(bucket.name, [key]);
            setSelected(key);
            setShowDetail(true);
            refresh();
          }} />
      )}
      {viewer && (
        <ImageViewer bucket={bucket} keys={viewer.keys} start={viewer.start} onMove={setSelected} onClose={() => setViewer(null)} />
      )}
      {dropHover !== null && <DropOverlay count={dropHover} dest={`${bucket.name}/${prefix}`} blocked={dropBlock} />}
      {uploads && <UploadPanel rows={uploads} onClose={() => setUploads(null)} />}

      {settingsOpen && (
        <SettingsDialog who={who} keyMode={account !== null} loggedIn={view !== 'auth'} uploading={uploading}
          onClose={() => setSettingsOpen(false)} onLoggedIn={refresh}
          onLoggedOut={() => {
            setSettingsOpen(false);
            setAccount(null);
            // 다시 로그인하면 기본 환경(QD)에서 시작한다.
            setEnvIndex(0);
            setPicked(null);
            setItems([]);
            setSelected(null);
            setShowDetail(false);
            setView('auth');
            showToast('로그아웃했습니다');
          }} />
      )}

      <div className={toast.show ? 'toast show' : 'toast'} role="status">{toast.text}</div>
    </div>
  );
}
