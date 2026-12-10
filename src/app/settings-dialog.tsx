'use client';

import { useEffect, useState } from 'react';
import { getVersion } from '@tauri-apps/api/app';
import { CONFIG } from '@/config';
import { savedTheme, saveTheme, type Theme } from '@/lib/theme';
import { logoutAction } from './actions';
import { useModal } from './entry-dialogs';

const THEMES: [Theme, string][] = [['system', '시스템 설정'], ['light', '라이트'], ['dark', '다크']];

export function SettingsDialog({ onLoggedOut, onClose }: { onLoggedOut(): void; onClose(): void }) {
  const ref = useModal();
  const [theme, setTheme] = useState<Theme>(savedTheme);
  const [version, setVersion] = useState('');
  const [confirming, setConfirming] = useState(false);
  const [busy, setBusy] = useState(false);
  const [failure, setFailure] = useState('');

  useEffect(() => { getVersion().then(setVersion, () => {}); }, []);

  const pick = (t: Theme) => {
    setTheme(t);
    saveTheme(t);
  };

  async function logout() {
    setBusy(true);
    setFailure('');
    const r = await logoutAction();
    if (r.ok) return onLoggedOut();
    setFailure(r.message);
    setBusy(false);
  }

  return (
    <dialog ref={ref} onClose={onClose} onCancel={ev => { if (busy) ev.preventDefault(); }}>
      <form method="dialog" className="settings">
        <h2>설정</h2>

        <section>
          <h3 id="theme-label">테마</h3>
          <div className="seg" role="radiogroup" aria-labelledby="theme-label">
            {THEMES.map(([value, label]) => (
              <label key={value}>
                <input type="radio" name="theme" value={value} checked={theme === value} onChange={() => pick(value)} />
                {label}
              </label>
            ))}
          </div>
        </section>

        <section>
          <h3>계정</h3>
          {confirming ? (
            <div className="confirm">
              <p>로그아웃할까요? 다시 쓰려면 브라우저에서 로그인을 승인해야 합니다.</p>
              <button className="btn" type="button" onClick={() => setConfirming(false)} disabled={busy}>취소</button>
              <button className="btn danger solid" type="button" onClick={logout} disabled={busy}>{busy ? '로그아웃 중…' : '로그아웃'}</button>
            </div>
          ) : (
            <div className="account">
              <span className="muted">{CONFIG.sso.accountId} · {CONFIG.sso.roleName} · {CONFIG.region}</span>
              <button className="btn danger" type="button" onClick={() => setConfirming(true)}>로그아웃</button>
            </div>
          )}
          <div className="err" role="status">{failure}</div>
        </section>

        <div className="dlg-foot">
          {version && <span className="muted" style={{ marginRight: 'auto', alignSelf: 'center' }}>버전 {version}</span>}
          <button className="btn" value="close" disabled={busy}>닫기</button>
        </div>
      </form>
    </dialog>
  );
}
