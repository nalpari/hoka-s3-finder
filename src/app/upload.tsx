'use client';

import { useEffect, useRef } from 'react';
import { isTauri } from '@tauri-apps/api/core';
import { getCurrentWebview } from '@tauri-apps/api/webview';

export type UploadRow = { name: string; key: string; state: 'wait' | 'up' | 'done' | 'fail'; message?: string };

// 데스크톱 앱은 파일을 끌어 오면 경로를 넘겨준다(hover: 끌고 있는 파일 수, 떠나면 null).
// 웹에서는 경로를 알 수 없어 브라우저가 파일을 열어 화면이 바뀌지 않게 막기만 한다.
export function useFileDrop(onHover: (count: number | null) => void, onDrop: (paths: string[]) => void) {
  const latest = useRef({ onHover, onDrop });
  useEffect(() => { latest.current = { onHover, onDrop }; });
  useEffect(() => {
    if (!isTauri()) {
      const stop = (ev: DragEvent) => ev.preventDefault();
      window.addEventListener('dragover', stop);
      window.addEventListener('drop', stop);
      return () => {
        window.removeEventListener('dragover', stop);
        window.removeEventListener('drop', stop);
      };
    }
    let unlisten: (() => void) | undefined;
    let gone = false;
    getCurrentWebview().onDragDropEvent(({ payload }) => {
      if (payload.type === 'enter') latest.current.onHover(payload.paths.length);
      else if (payload.type === 'leave') latest.current.onHover(null);
      else if (payload.type === 'drop') {
        latest.current.onHover(null);
        latest.current.onDrop(payload.paths);
      }
    }).then(u => { if (gone) u(); else unlisten = u; }, () => {});
    return () => { gone = true; unlisten?.(); };
  }, []);
}

const card = { fill: 'none', stroke: 'currentColor', strokeWidth: 1.6, strokeLinecap: 'round', strokeLinejoin: 'round' } as const;

// 파일을 끌고 들어오면 창 전체를 덮는다. 놓을 곳은 창 어디든 같다(지금 폴더).
export function DropOverlay({ count, dest, blocked }: { count: number; dest: string; blocked: string | null }) {
  return (
    <div className={blocked ? 'drop is-blocked' : 'drop'} role="status" aria-live="polite">
      <div className="drop-cards" aria-hidden="true">
        <span className="drop-card c-doc">
          <svg viewBox="0 0 24 24" {...card}><path d="M6 3h8l4 4v14H6z" /><path d="M14 3v4h4M9 12h6M9 16h6" /></svg>
        </span>
        <span className="drop-card c-folder">
          <svg viewBox="0 0 24 24" {...card}><path d="M3 7.5V18a1.5 1.5 0 0 0 1.5 1.5h15A1.5 1.5 0 0 0 21 18v-8.5A1.5 1.5 0 0 0 19.5 8H12l-2-2.5H4.5A1.5 1.5 0 0 0 3 7z" /></svg>
        </span>
        <span className="drop-card c-image">
          <svg viewBox="0 0 24 24" {...card} strokeWidth={2}><rect x="3.5" y="4.5" width="17" height="15" rx="2.5" /><circle cx="9" cy="10" r="1.8" /><path d="m4 18 5-5 3.5 3.5L15 14l5 5" /></svg>
        </span>
      </div>
      <p className="drop-title">{blocked ? '여기에는 올릴 수 없습니다' : count > 1 ? `파일 ${count}개를 여기에 놓아 올리기` : '여기에 놓아 올리기'}</p>
      <p className="drop-sub">
        {blocked ?? <><span className="mono">{dest}</span> 에 올립니다. 한 번에 5개, 합계 100MB까지.</>}
      </p>
    </div>
  );
}

const STATE_LABEL: Record<UploadRow['state'], string> = { wait: '대기', up: '올리는 중', done: '완료', fail: '실패' };

export function UploadPanel({ rows, onClose }: { rows: UploadRow[]; onClose(): void }) {
  const finished = rows.every(r => r.state === 'done' || r.state === 'fail');
  const done = rows.filter(r => r.state === 'done').length;
  return (
    <section className="uploads" aria-label="올리기 진행">
      <header>
        <b>{finished ? `올리기 끝: ${done}개 완료, ${rows.length - done}개 실패` : `올리는 중 ${done} / ${rows.length}`}</b>
        {finished && <button className="btn ghost" type="button" onClick={onClose}>닫기</button>}
      </header>
      <ul>
        {rows.map(r => (
          <li key={r.key} data-state={r.state}>
            <span className="mono" title={r.key}>{r.name}</span>
            <span className="state">{STATE_LABEL[r.state]}</span>
            {r.message && <p className="err">{r.message}</p>}
          </li>
        ))}
      </ul>
    </section>
  );
}
