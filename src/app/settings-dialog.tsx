'use client';

import { useEffect, useState, type KeyboardEvent } from 'react';
import { getVersion } from '@tauri-apps/api/app';
import { savedTheme, saveTheme, type Theme } from '@/lib/theme';
import { checkUpdateAction, installUpdateAction, logoutAction } from './actions';
import { useModal } from './entry-dialogs';
import { LoginForm } from './login';

type Tab = 'display' | 'account' | 'about';
const TABS: [Tab, string][] = [['display', '화면'], ['account', '계정'], ['about', '정보']];
const THEMES: [Theme, string][] = [['system', '시스템 설정'], ['light', '라이트'], ['dark', '다크']];

export function SettingsDialog({ who, keyMode, loggedIn, uploading, onLoggedIn, onLoggedOut, onClose }: {
  who: string; keyMode: boolean; loggedIn: boolean; uploading: boolean; onLoggedIn(): void; onLoggedOut(): void; onClose(): void;
}) {
  const ref = useModal();
  const [tab, setTab] = useState<Tab>('display');
  const [theme, setTheme] = useState<Theme>(savedTheme);
  const [version, setVersion] = useState('');
  const [confirming, setConfirming] = useState(false);
  const [busy, setBusy] = useState(false);
  const [failure, setFailure] = useState('');
  // 업데이트: 확인 → (새 버전) [지금 업데이트] → 받는 중 %. 창을 다시 열면 처음부터.
  const [upd, setUpd] = useState<{ phase: 'idle' | 'checking' | 'found' | 'installing'; version?: string; percent?: number; note?: string }>({ phase: 'idle' });
  const installing = upd.phase === 'installing';

  useEffect(() => { getVersion().then(setVersion, () => {}); }, []);

  const pick = (t: Theme) => {
    setTheme(t);
    saveTheme(t);
  };

  // 세로 탭 목록: 위·아래 화살표로 옮긴다.
  const onTabKey = (ev: KeyboardEvent<HTMLButtonElement>) => {
    if (ev.key !== 'ArrowDown' && ev.key !== 'ArrowUp') return;
    ev.preventDefault();
    const i = TABS.findIndex(([t]) => t === tab);
    const next = TABS[(i + (ev.key === 'ArrowDown' ? 1 : TABS.length - 1)) % TABS.length][0];
    setTab(next);
    document.getElementById(`settings-tab-${next}`)?.focus();
  };

  async function checkUpdate() {
    setUpd({ phase: 'checking' });
    const r = await checkUpdateAction();
    if (!r.ok) return setUpd({ phase: 'idle', note: `확인하지 못했습니다: ${r.message}` });
    setUpd(r.data ? { phase: 'found', version: r.data.version, note: `새 버전 ${r.data.version}이 있습니다` } : { phase: 'idle', note: '최신 버전입니다' });
  }

  async function installUpdate() {
    if (uploading) return setUpd({ ...upd, note: '파일을 올리는 중에는 업데이트할 수 없습니다' });
    setUpd({ ...upd, phase: 'installing', percent: 0 });
    const r = await installUpdateAction(percent => setUpd(u => ({ ...u, percent })));
    // 성공하면 앱이 다시 시작돼 여기까지 오지 않는다.
    if (!r.ok) setUpd({ phase: 'idle', note: `업데이트하지 못했습니다: ${r.message}` });
  }

  async function logout() {
    setBusy(true);
    setFailure('');
    const r = await logoutAction();
    if (r.ok) return onLoggedOut();
    setFailure(r.message);
    setBusy(false);
  }

  return (
    <dialog ref={ref} onClose={onClose} onCancel={ev => { if (busy || installing) ev.preventDefault(); }}>
      <form method="dialog" className="settings">
        <h2>설정</h2>

        <div className="settings-body">
          <div className="tabs" role="tablist" aria-orientation="vertical" aria-label="설정 항목">
            {TABS.map(([value, label]) => (
              <button key={value} id={`settings-tab-${value}`} type="button" role="tab" aria-selected={tab === value}
                aria-controls="settings-panel" tabIndex={tab === value ? 0 : -1} onClick={() => setTab(value)} onKeyDown={onTabKey}>
                {label}
              </button>
            ))}
          </div>

          <div className="panel" id="settings-panel" role="tabpanel" aria-labelledby={`settings-tab-${tab}`}>
            {tab === 'display' ? (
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
            ) : tab === 'about' ? (
              <section>
                <h3>버전</h3>
                {version && <p className="muted">현재 버전 {version}</p>}
                <div className="update-row">
                  {upd.phase === 'found' || installing ? (
                    <button className="btn primary" type="button" onClick={installUpdate} disabled={installing}>
                      {installing ? <><span className="spinner" aria-hidden />받는 중… {upd.percent}%</> : '지금 업데이트'}
                    </button>
                  ) : (
                    <button className="btn" type="button" onClick={checkUpdate} disabled={upd.phase === 'checking'}>
                      {upd.phase === 'checking' ? <><span className="spinner" aria-hidden />확인 중…</> : '업데이트 확인'}
                    </button>
                  )}
                  <span role="status">{upd.note}</span>
                </div>
                {(upd.phase === 'found' || installing) && <p className="muted">업데이트하면 앱이 다시 시작됩니다.</p>}
              </section>
            ) : (
              <section>
                <h3>계정</h3>
                {!loggedIn ? (
                  <LoginForm prompt="로그인되어 있지 않습니다." onLoggedIn={onLoggedIn} />
                ) : confirming ? (
                  <div className="confirm">
                    <p>{keyMode ? '로그아웃할까요? 이 PC에 저장된 액세스 키가 지워집니다.' : '로그아웃할까요? 다시 쓰려면 브라우저에서 로그인을 승인해야 합니다.'}</p>
                    <button className="btn" type="button" onClick={() => setConfirming(false)} disabled={busy}>취소</button>
                    <button className="btn danger solid" type="button" onClick={logout} disabled={busy || installing}>{busy ? '로그아웃 중…' : '로그아웃'}</button>
                  </div>
                ) : (
                  <div className="account">
                    <span className="muted">{who}</span>
                    <button className="btn danger" type="button" onClick={() => setConfirming(true)} disabled={installing}>로그아웃</button>
                  </div>
                )}
                <div className="err" role="status">{failure}</div>
              </section>
            )}
          </div>
        </div>

        <div className="dlg-foot">
          <button className="btn" value="close" disabled={busy || installing}>닫기</button>
        </div>
      </form>
    </dialog>
  );
}
