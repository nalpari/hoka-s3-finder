'use client';

import { useEffect, useState, type ReactNode } from 'react';
import type { Bucket } from '@/lib/buckets';
import { save } from '@tauri-apps/plugin-dialog';
import { fmtDate, fmtSize, MAX_FOLDER_OBJECTS, parentOf, previewKind, type Entry } from '@/lib/view';
import { publicUrl } from '@/lib/export';
import { downloadAction, getPreview, type Preview } from './actions';

type Props = {
  bucket: Bucket;
  entry: Entry | null;
  searching: boolean;
  onOpenFolder(key: string): void;
  onRename(): void;
  onDelete(): void;
  onBack(): void;
  onToast(msg: string): void;
  onView(key: string): void;
};

export function DetailPanel({ bucket, entry, searching, onOpenFolder, onRename, onDelete, onBack, onToast, onView }: Props) {
  const back = <button className="btn ghost back" type="button" onClick={onBack}>← 목록</button>;
  if (!entry) {
    return <>{back}<p className="note"><strong>항목을 고르세요.</strong> 파일을 누르면 미리보기와 key 가 여기에 나옵니다. 폴더는 한 번 눌러 고르고, 두 번 누르면 들어갑니다.</p></>;
  }

  const copy = (text: string, msg: string) => {
    navigator.clipboard.writeText(text).then(() => onToast(msg), () => onToast('복사하지 못했습니다'));
  };
  const writeBlock = !bucket.writable
    ? <p className="note"><strong>읽기 전용 버킷</strong>입니다. 배치가 읽어 가는 연동 데이터라 이 도구에서는 이름 바꾸기와 삭제를 막아 두었습니다.</p>
    : entry.kind === 'folder' && entry.count > MAX_FOLDER_OBJECTS
      ? <p className="note"><strong>{entry.count.toLocaleString()}개</strong>가 들어 있어 한 번에 다룰 수 있는 1,000개를 넘습니다. 하위 폴더로 나눠서 작업하세요.</p>
      : <div className="danger-zone"><button className="btn" type="button" onClick={onRename}>이름 바꾸기</button><button className="btn danger" type="button" onClick={onDelete}>삭제</button></div>;

  if (entry.kind === 'folder') {
    return (
      <>
        {back}
        <div><h2>{entry.name}/</h2><p className="kind">폴더</p></div>
        <dl className="meta">
          <dt>들어 있는 객체</dt><dd className="num">{entry.count.toLocaleString()}개</dd>
          <dt>합계 크기</dt><dd className="num">{fmtSize(entry.size)}</dd>
          <dt>전체 경로</dt><dd className="mono">{entry.key}</dd>
        </dl>
        <div className="row-actions">
          <button className="btn primary" type="button" onClick={() => onOpenFolder(entry.key)}>폴더 열기</button>
          <button className="btn" type="button" onClick={() => copy(entry.key, '경로를 복사했습니다')}>경로 복사</button>
        </div>
        {writeBlock}
      </>
    );
  }

  // key가 바뀌면 미리보기 상태를 새로 시작한다.
  return <FileDetail key={entry.key} bucket={bucket} entry={entry} searching={searching} back={back} writeBlock={writeBlock} copy={copy} onToast={onToast} onView={onView} />;
}

function FileDetail({ bucket, entry, searching, back, writeBlock, copy, onToast, onView }: {
  bucket: Bucket; entry: Entry; searching: boolean; back: ReactNode; writeBlock: ReactNode;
  copy(text: string, msg: string): void; onToast(msg: string): void; onView(key: string): void;
}) {
  const [preview, setPreview] = useState<Preview | null>(null);
  const [failed, setFailed] = useState<string | null>(null);
  const [downloading, setDownloading] = useState(false);

  useEffect(() => {
    let cancelled = false;
    getPreview(bucket.name, entry.key).then(r => {
      if (cancelled) return;
      if (r.ok) setPreview(r.data);
      else setFailed(r.message);
    });
    return () => { cancelled = true; };
  }, [bucket.name, entry.key]);

  async function download() {
    try {
      const path = await save({ defaultPath: entry.name });
      if (!path) return;
      setDownloading(true);
      const r = await downloadAction(bucket.name, entry.key, path);
      onToast(r.ok ? '내려받았습니다' : r.message);
    } catch (e) {
      onToast(String(e));
    } finally {
      setDownloading(false);
    }
  }

  const kind = previewKind(entry.key);
  const url = bucket.publicBaseUrl && publicUrl(bucket.publicBaseUrl, entry.key);
  const ext = entry.name.match(/\.([^.]+)$/)?.[1].toUpperCase();
  let box: ReactNode;
  if (failed) box = <div className="preview none">{failed}</div>;
  else if (!preview) box = <div className="preview none">미리보기를 불러오는 중…</div>;
  else if (kind === 'image') {
    box = (
      <div>
        {/* eslint-disable-next-line @next/next/no-img-element -- 5분짜리 presigned S3 URL이라 next/image 최적화를 쓸 수 없다 */}
        <button className="preview zoom" type="button" title="크게 보기" onClick={() => onView(entry.key)}><img src={preview.url} alt={`${entry.name} 미리보기`} /></button>
        <p className="preview-note">미리보기 링크는 5분 뒤 만료됩니다.</p>
      </div>
    );
  } else if (kind === 'text') box = <div className="preview text"><pre>{preview.text}</pre></div>;
  else box = <div className="preview none">{ext ?? '이 형식'} 파일은 미리 볼 수 없습니다. 내려받아 여세요.</div>;

  return (
    <>
      {back}
      <div><h2>{entry.name}</h2><p className="kind">{searching ? parentOf(entry.key) : ''}</p></div>
      {box}
      <div className="row-actions">
        <button className="btn primary wide" type="button" onClick={download} disabled={downloading}>{downloading ? '내려받는 중…' : '내려받기'}</button>
        <button className={bucket.publicBaseUrl ? 'btn' : 'btn wide'} type="button" onClick={() => copy(entry.key, 'key 를 복사했습니다')}>key 복사</button>
        {url && (
          <button className="btn" type="button" onClick={() => copy(url, '공개 URL 을 복사했습니다')}>공개 URL 복사</button>
        )}
      </div>
      {writeBlock}
      <dl className="meta">
        <dt>크기</dt><dd className="num">{fmtSize(entry.size)} <span className="muted">({entry.size.toLocaleString()} B)</span></dd>
        <dt>형식</dt><dd>{preview?.contentType ?? '—'}</dd>
        <dt>수정일</dt><dd className="num">{fmtDate(entry.lastModified)}</dd>
        <dt>key</dt><dd className="mono">{entry.key}</dd>
      </dl>
    </>
  );
}

// 체크박스로 하나 이상 고르면 상세 대신 나온다.
export function SelectionPanel({ entries, writable, onClear, onExport, onCopyUrls, onDelete, onBack }: {
  entries: Entry[]; writable: boolean; onClear(): void; onExport(): void; onCopyUrls?: () => void; onDelete(): void; onBack(): void;
}) {
  const folders = entries.filter(e => e.kind === 'folder');
  const objects = entries.reduce((n, e) => n + (e.kind === 'folder' ? e.count : 1), 0);
  const tooBig = folders.filter(e => e.count > MAX_FOLDER_OBJECTS);
  return (
    <>
      <button className="btn ghost back" type="button" onClick={onBack}>← 목록</button>
      <div>
        <h2>{entries.length}개 선택됨</h2>
        <p className="kind">폴더 {folders.length}개 · 파일 {entries.length - folders.length}개 · 객체 {objects.toLocaleString()}개</p>
      </div>
      <ul className="moves">
        {entries.slice(0, 8).map(e => <li key={e.key}>{e.key}</li>)}
        {entries.length > 8 && <li className="more">외 {entries.length - 8}개</li>}
      </ul>
      <div className="row-actions">
        <button className="btn primary wide" type="button" onClick={onExport}>엑셀(CSV)로 저장</button>
        {onCopyUrls && <button className="btn wide" type="button" onClick={onCopyUrls}>공개 URL 복사</button>}
      </div>
      {writable && tooBig.length > 0 && (
        <p className="note"><strong>{tooBig.map(e => e.name).join(', ')}</strong> 폴더는 객체가 1,000개를 넘어 한 번에 지울 수 없습니다. 빼고 고르거나 하위 폴더로 나눠서 지우세요.</p>
      )}
      {writable && tooBig.length === 0 && objects > MAX_FOLDER_OBJECTS && (
        <p className="note">고른 객체가 모두 <strong>{objects.toLocaleString()}개</strong>라 한 번에 지울 수 있는 1,000개를 넘습니다. 나눠서 지우세요.</p>
      )}
      <div className="danger-zone">
        <button className="btn" type="button" onClick={onClear}>선택 해제</button>
        {writable && <button className="btn danger" type="button" onClick={onDelete} disabled={objects > MAX_FOLDER_OBJECTS}>삭제</button>}
      </div>
    </>
  );
}
