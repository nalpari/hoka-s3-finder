'use client';

import { useEffect, useRef, useState, type FormEvent, type SyntheticEvent } from 'react';
import type { Bucket } from '@/lib/buckets';
import { plannedMoves, renameProblem, type Entry, type S3Item } from '@/lib/view';
import { createFolderAction, deleteManyAction, renameAction } from './actions';

// 네이티브 <dialog>를 열고, 개발 모드의 effect 두 번 실행에도 한 번만 연다.
export function useModal() {
  const ref = useRef<HTMLDialogElement>(null);
  useEffect(() => {
    if (ref.current && !ref.current.open) ref.current.showModal();
  }, []);
  return ref;
}

// [취소]는 type="button"이어야 한다. 제출 버튼이면 입력란에서 Enter가 첫 버튼인 [취소]를 눌러 창이 닫힌다.
const submitter = (ev: FormEvent<HTMLFormElement>) =>
  ((ev.nativeEvent as SubmitEvent).submitter as HTMLButtonElement | null)?.value;

// 작업 중 ESC로 닫히면 결과를 못 보고 목록도 낡은 채 남는다.
const holdWhile = (busy: boolean) => (ev: SyntheticEvent<HTMLDialogElement>) => { if (busy) ev.preventDefault(); };

// 시안의 diffMark: 바뀐 가운데 부분만 강조한다.
function DiffMark({ from, to }: { from: string; to: string }) {
  let a = 0;
  while (a < from.length && a < to.length && from[a] === to[a]) a++;
  let b = 0;
  while (b < from.length - a && b < to.length - a && from[from.length - 1 - b] === to[to.length - 1 - b]) b++;
  return <>{to.slice(0, a)}{to.length - a - b > 0 && <ins>{to.slice(a, to.length - b)}</ins>}{to.slice(to.length - b)}</>;
}

export function RenameDialog({ bucket, items, entry, onDone, onClose }: {
  bucket: Bucket; items: S3Item[]; entry: Entry; onDone(to: string, moved: number): void; onClose(): void;
}) {
  const ref = useModal();
  const input = useRef<HTMLInputElement>(null);
  const [to, setTo] = useState(entry.key);
  const [busy, setBusy] = useState(false);
  const [failure, setFailure] = useState('');
  const isFolder = entry.kind === 'folder';

  // 마지막 경로 조각(확장자 앞까지)을 골라 둔 채 연다.
  useEffect(() => {
    const k = entry.key;
    const end = isFolder ? k.length - 1 : k.lastIndexOf('.');
    input.current?.focus();
    input.current?.setSelectionRange(k.lastIndexOf('/', isFolder ? k.length - 2 : k.length) + 1, end > 0 ? end : k.length);
  }, [entry.key, isFolder]);

  const target = to.trim();
  const unchanged = target === entry.key;
  const problem = unchanged ? '' : renameProblem(items, entry, target);
  const moves = plannedMoves(items, entry, target);

  async function submit(ev: FormEvent<HTMLFormElement>) {
    if (submitter(ev) !== 'ok') return;
    ev.preventDefault();
    setBusy(true);
    setFailure('');
    const r = await renameAction(bucket.name, entry.key, target);
    if (r.ok) return onDone(target, r.data);
    setFailure(r.message);
    setBusy(false);
  }

  return (
    <dialog ref={ref} onClose={onClose} onCancel={holdWhile(busy)}>
      <form method="dialog" className={busy ? 'busy' : undefined} onSubmit={submit}>
        <h2>이름 바꾸기</h2>
        <p className="muted">
          {isFolder
            ? `폴더 안의 객체 ${moves.length}개를 새 경로로 모두 복사한 뒤 원본을 지웁니다. 하나라도 실패하면 원본은 그대로 둡니다.`
            : '새 key 로 복사한 뒤 원본을 지웁니다. key 를 바꾸면 다른 폴더로 옮겨집니다.'}
        </p>
        <label className="field">새 key
          <input ref={input} spellCheck={false} autoComplete="off" value={to} disabled={busy} aria-invalid={problem !== ''}
            onChange={ev => { setTo(ev.target.value); setFailure(''); }} />
        </label>
        <div className="err" role="status">{problem || failure}</div>
        <p className="moves-label">옮겨질 객체 {moves.length}개</p>
        <ul className="moves">
          {moves.slice(0, 4).map(([from, dest]) => (
            <li key={from}><span className="from">{from}</span>{unchanged ? dest : <DiffMark from={from} to={dest} />}</li>
          ))}
          {moves.length > 4 && <li className="more">외 {moves.length - 4}개</li>}
        </ul>
        <div className="progress"><i /></div>
        <div className="dlg-foot">
          <button className="btn" type="button" onClick={() => ref.current?.close()} disabled={busy}>취소</button>
          <button className="btn primary" value="ok" disabled={unchanged || problem !== '' || busy}>{busy ? '옮기는 중…' : '이름 바꾸기'}</button>
        </div>
      </form>
    </dialog>
  );
}

// expected는 창을 열 때 본 객체 key 전부. 그 뒤 폴더에 새 파일이 생기면 서버가 아무것도 지우지 않는다.
export function DeleteDialog({ bucket, entry, expected, onDone, onClose }: {
  bucket: Bucket; entry: Entry; expected: string[]; onDone(removed: number): void; onClose(): void;
}) {
  const ref = useModal();
  const [typed, setTyped] = useState('');
  const [busy, setBusy] = useState(false);
  const [failure, setFailure] = useState('');
  const count = entry.kind === 'folder' ? entry.count : 1;

  async function submit(ev: FormEvent<HTMLFormElement>) {
    if (submitter(ev) !== 'ok') return;
    ev.preventDefault();
    setBusy(true);
    setFailure('');
    const r = await deleteManyAction(bucket.name, [entry.key], expected);
    if (r.ok) return onDone(r.data);
    setFailure(r.message);
    setBusy(false);
  }

  return (
    <dialog ref={ref} onClose={onClose} onCancel={holdWhile(busy)}>
      <form method="dialog" className={busy ? 'busy' : undefined} onSubmit={submit}>
        <h2>{entry.kind === 'folder' ? `폴더 삭제: 객체 ${count}개` : '파일 삭제'}</h2>
        <p>이 버킷은 버전 관리가 꺼져 있어 지우면 되돌릴 수 없습니다. 이 key 를 저장해 둔 화면(FO·BO)에서는 이미지가 깨집니다.</p>
        <div className="target">{entry.key}</div>
        <label className="field">확인하려면 위 경로를 그대로 입력하세요
          <input spellCheck={false} autoComplete="off" autoFocus value={typed} disabled={busy} onChange={ev => setTyped(ev.target.value)} />
        </label>
        <div className="err" role="status">{failure}</div>
        <div className="progress"><i /></div>
        <div className="dlg-foot">
          <button className="btn" type="button" onClick={() => ref.current?.close()} disabled={busy}>취소</button>
          <button className="btn danger solid" value="ok" disabled={typed !== entry.key || busy}>
            {busy ? '지우는 중…' : entry.kind === 'folder' ? `${count}개 영구 삭제` : '영구 삭제'}
          </button>
        </div>
      </form>
    </dialog>
  );
}

// 체크박스로 고른 여러 항목을 지운다. 경로 대신 '삭제'를 입력해 확인한다.
// expected는 이 창에 보인 객체 key 전부(폴더 표식 포함). 서버가 다시 조회한 결과와 다르면 아무것도 지우지 않는다.
export function DeleteManyDialog({ bucket, entries, expected, onDone, onFailed, onClose }: {
  bucket: Bucket; entries: Entry[]; expected: string[]; onDone(removed: number): void; onFailed(message: string): void; onClose(): void;
}) {
  const ref = useModal();
  const [typed, setTyped] = useState('');
  const [busy, setBusy] = useState(false);
  const objects = expected.length;

  async function submit(ev: FormEvent<HTMLFormElement>) {
    if (submitter(ev) !== 'ok') return;
    ev.preventDefault();
    setBusy(true);
    const r = await deleteManyAction(bucket.name, entries.map(e => e.key), expected);
    if (r.ok) onDone(r.data);
    else onFailed(r.message);
  }

  return (
    <dialog ref={ref} onClose={onClose} onCancel={holdWhile(busy)}>
      <form method="dialog" className={busy ? 'busy' : undefined} onSubmit={submit}>
        <h2>{entries.length}개 항목 삭제: 객체 {objects}개</h2>
        <p>이 버킷은 버전 관리가 꺼져 있어 지우면 되돌릴 수 없습니다. 이 key 를 저장해 둔 화면(FO·BO)에서는 이미지가 깨집니다. 지우기 전에 모두 검사해 없는 항목이 있으면 아무것도 지우지 않습니다.</p>
        <ul className="moves">
          {entries.slice(0, 5).map(e => <li key={e.key}>{e.key}{e.kind === 'folder' && <span className="from">객체 {e.count}개</span>}</li>)}
          {entries.length > 5 && <li className="more">외 {entries.length - 5}개</li>}
        </ul>
        <label className="field">확인하려면 ‘삭제’를 입력하세요
          <input spellCheck={false} autoComplete="off" autoFocus value={typed} disabled={busy} onChange={ev => setTyped(ev.target.value)} />
        </label>
        <div className="progress"><i /></div>
        <div className="dlg-foot">
          <button className="btn" type="button" onClick={() => ref.current?.close()} disabled={busy}>취소</button>
          <button className="btn danger solid" value="ok" disabled={typed.trim() !== '삭제' || busy}>
            {busy ? '지우는 중…' : `${objects}개 영구 삭제`}
          </button>
        </div>
      </form>
    </dialog>
  );
}

// 지금 폴더 아래에 빈 폴더를 만든다. 서버도 같은 규칙으로 다시 검사한다.
export function NewFolderDialog({ bucket, prefix, entries, onDone, onClose }: {
  bucket: Bucket; prefix: string; entries: Entry[]; onDone(key: string): void; onClose(): void;
}) {
  const ref = useModal();
  const [name, setName] = useState('');
  const [busy, setBusy] = useState(false);
  const [failure, setFailure] = useState('');
  const trimmed = name.trim();
  const problem = trimmed.includes('/') ? '이름에 / 를 쓸 수 없습니다.'
    : trimmed === '.' || trimmed === '..' ? '쓸 수 없는 이름입니다.'
    : entries.some(e => e.name === trimmed) ? `이미 있는 이름입니다: ${trimmed}` : '';

  async function submit(ev: FormEvent<HTMLFormElement>) {
    if (submitter(ev) !== 'ok') return;
    ev.preventDefault();
    setBusy(true);
    setFailure('');
    const r = await createFolderAction(bucket.name, prefix, trimmed);
    if (r.ok) return onDone(r.data);
    setFailure(r.message);
    setBusy(false);
  }

  return (
    <dialog ref={ref} onClose={onClose} onCancel={holdWhile(busy)}>
      <form method="dialog" className={busy ? 'busy' : undefined} onSubmit={submit}>
        <h2>새 폴더</h2>
        <p className="muted">만들 위치: <span className="mono">{bucket.name}/{prefix}</span></p>
        <label className="field">폴더 이름
          <input spellCheck={false} autoComplete="off" autoFocus value={name} disabled={busy} aria-invalid={problem !== ''}
            onChange={ev => { setName(ev.target.value); setFailure(''); }} />
        </label>
        <div className="err" role="status">{problem || failure}</div>
        <div className="progress"><i /></div>
        <div className="dlg-foot">
          <button className="btn" type="button" onClick={() => ref.current?.close()} disabled={busy}>취소</button>
          <button className="btn primary" value="ok" disabled={!trimmed || problem !== '' || busy}>{busy ? '만드는 중…' : '만들기'}</button>
        </div>
      </form>
    </dialog>
  );
}
