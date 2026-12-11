'use client';

import { useId, useState, type KeyboardEvent } from 'react';
import { openUrl } from '@tauri-apps/plugin-opener';
import { finishLoginAction, keyLoginAction, startLoginAction } from './actions';

type Method = 'sso' | 'key';
const METHODS: [Method, string][] = [['sso', 'SSO'], ['key', '액세스 키']];

// 마지막에 쓴 방식을 먼저 고른다(PC마다).
function savedMethod(): Method {
  try { return localStorage.getItem('loginMethod') === 'key' ? 'key' : 'sso'; } catch { return 'sso'; }
}
function saveMethod(m: Method) {
  try { localStorage.setItem('loginMethod', m); } catch { /* 저장 못 해도 이번 선택은 그대로 쓴다 */ }
}

// 메인 배너와 설정 계정 탭이 같이 쓴다. 바깥이 <form method="dialog">일 수 있어 form을 두지 않는다.
export function LoginForm({ bucket, prompt, onLoggedIn }: { bucket: string; prompt: string; onLoggedIn(): void }) {
  const name = useId();
  const [method, setMethod] = useState<Method>(savedMethod);
  const [phase, setPhase] = useState<'idle' | 'busy' | 'waiting'>('idle');
  const [code, setCode] = useState<{ userCode: string; verificationUriComplete: string } | null>(null);
  const [message, setMessage] = useState<string | null>(null);
  const [id, setId] = useState('');
  const [secret, setSecret] = useState('');

  const pick = (m: Method) => {
    setMethod(m);
    saveMethod(m);
    setMessage(null);
  };

  // 링크는 사용자가 누르므로 팝업 차단에 걸리지 않는다.
  async function ssoLogin() {
    setPhase('busy');
    setMessage(null);
    const started = await startLoginAction();
    if (!started.ok) {
      setMessage(started.message);
      setPhase('idle');
      return;
    }
    setCode(started.data);
    setPhase('waiting');
    const done = await finishLoginAction();
    if (done.ok) return onLoggedIn();
    setMessage(done.message);
    setCode(null);
    setPhase('idle');
  }

  async function keyLogin() {
    setPhase('busy');
    setMessage(null);
    const r = await keyLoginAction(id, secret, bucket);
    if (r.ok) return onLoggedIn();
    setMessage(r.message);
    setPhase('idle');
  }

  // Enter가 바깥 설정 창 form을 제출(창 닫기)하지 않게 막는다.
  const onEnter = (ev: KeyboardEvent<HTMLInputElement>) => {
    if (ev.key !== 'Enter') return;
    ev.preventDefault();
    if (phase === 'idle') keyLogin();
  };

  if (phase === 'waiting' && code) {
    return (
      <div className="login">
        <div className="login-row">
          <p>브라우저에서 로그인을 마치세요. 확인 코드 <code>{code.userCode}</code></p>
          <a className="btn" href={code.verificationUriComplete} onClick={e => { e.preventDefault(); openUrl(code.verificationUriComplete).catch(err => setMessage(String(err))); }}>브라우저에서 열기</a>
        </div>
        {message && <p>{message}</p>}
      </div>
    );
  }

  return (
    <div className="login">
      <p>{message ?? prompt}</p>
      <div className="login-row">
        <div className="seg" role="radiogroup" aria-label="로그인 방식">
          {METHODS.map(([value, label]) => (
            <label key={value}>
              <input type="radio" name={name} value={value} checked={method === value} onChange={() => pick(value)} />
              {label}
            </label>
          ))}
        </div>
        {method === 'sso' ? (
          <button className="btn" type="button" onClick={ssoLogin} disabled={phase === 'busy'}>{phase === 'busy' ? '여는 중…' : '브라우저에서 로그인'}</button>
        ) : (<>
          <label className="field">Access Key ID
            <input value={id} onChange={e => setId(e.target.value)} onKeyDown={onEnter} autoComplete="off" spellCheck={false} />
          </label>
          <label className="field">Secret Access Key
            <input type="password" value={secret} onChange={e => setSecret(e.target.value)} onKeyDown={onEnter} autoComplete="off" />
          </label>
          <button className="btn" type="button" onClick={keyLogin} disabled={phase === 'busy' || !id.trim() || !secret.trim()}>{phase === 'busy' ? '확인 중…' : '로그인'}</button>
        </>)}
      </div>
    </div>
  );
}
