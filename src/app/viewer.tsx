'use client';

import { useEffect, useState, type KeyboardEvent } from 'react';
import type { Bucket } from '@/lib/buckets';
import { getPreview } from './actions';
import { useModal } from './entry-dialogs';

const line = { fill: 'none', stroke: 'currentColor', strokeWidth: 2, strokeLinecap: 'round', strokeLinejoin: 'round', 'aria-hidden': true } as const;

// 미리보기를 화면 가득. ←/→ 로 지금 목록의 이미지(keys) 사이를 오가고, 넘길 때마다 onMove로 목록 선택도 맞춘다.
export function ImageViewer({ bucket, keys: list, start, onMove, onClose }: {
  bucket: Bucket; keys: string[]; start: string; onMove(key: string): void; onClose(): void;
}) {
  const ref = useModal();
  // 검색으로 목록이 바뀌어 고른 이미지가 목록에 없으면 그 한 장만 보여 준다.
  const [keys] = useState(() => list.includes(start) ? list : [start]);
  const [index, setIndex] = useState(() => keys.indexOf(start));
  const [shot, setShot] = useState<{ key: string; url?: string; error?: string } | null>(null);
  const key = keys[index];
  const name = key.slice(key.lastIndexOf('/') + 1);

  useEffect(() => {
    let cancelled = false;
    getPreview(bucket.name, key).then(r => {
      if (!cancelled) setShot(r.ok ? { key, url: r.data.url } : { key, error: r.message });
    });
    return () => { cancelled = true; };
  }, [bucket.name, key]);

  const go = (step: number) => {
    const next = (index + step + keys.length) % keys.length;
    setIndex(next);
    onMove(keys[next]);
  };
  const onKey = (ev: KeyboardEvent) => {
    if (ev.key === 'ArrowLeft') go(-1);
    else if (ev.key === 'ArrowRight') go(1);
  };
  const current = shot?.key === key ? shot : null;

  return (
    <dialog ref={ref} className="viewer" aria-label={`${name} 크게 보기`} onClose={onClose} onKeyDown={onKey}>
      <header>
        <span className="mono" title={key}>{name}</span>
        <span className="num">{index + 1} / {keys.length}</span>
        <button className="btn ghost" type="button" onClick={() => ref.current?.close()} autoFocus>닫기</button>
      </header>
      {/* 이미지 바깥(어두운 바탕)을 누르면 닫힌다 */}
      <div className="stage" onClick={ev => { if (ev.target === ev.currentTarget) ref.current?.close(); }}>
        {!current && <p>불러오는 중…</p>}
        {current?.error && <p>{current.error}</p>}
        {/* eslint-disable-next-line @next/next/no-img-element -- 5분짜리 presigned S3 URL이라 next/image 최적화를 쓸 수 없다 */}
        {current?.url && <img src={current.url} alt={name} />}
      </div>
      {keys.length > 1 && <>
        <button className="nav prev" type="button" aria-label="이전 이미지" onClick={() => go(-1)}>
          <svg viewBox="0 0 24 24" {...line}><path d="m15 5-7 7 7 7" /></svg>
        </button>
        <button className="nav next" type="button" aria-label="다음 이미지" onClick={() => go(1)}>
          <svg viewBox="0 0 24 24" {...line}><path d="m9 5 7 7-7 7" /></svg>
        </button>
      </>}
    </dialog>
  );
}
