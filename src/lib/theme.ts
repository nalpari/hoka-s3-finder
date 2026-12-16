import { isTauri } from '@tauri-apps/api/core';
import { getCurrentWindow } from '@tauri-apps/api/window';

export type Theme = 'system' | 'light' | 'dark';

const KEY = 'theme';

// layout.tsx가 첫 화면을 그리기 전에 같은 키를 읽어 깜빡임 없이 적용한다.
export const THEME_BOOT = `try{var t=localStorage.getItem('${KEY}');if(t==='light'||t==='dark')document.documentElement.dataset.theme=t}catch(e){}`;

export function savedTheme(): Theme {
  try {
    const t = localStorage.getItem(KEY);
    return t === 'light' || t === 'dark' ? t : 'system';
  } catch {
    return 'system';
  }
}

type Bar = 'light' | 'dark' | null;

// 창 제목 표시줄 값. PRD 화면은 라이트 색뿐이라 라이트, 'system'은 null(OS를 따름).
// setTheme(null)은 창을 다시 그리지 않아, 명시 값을 준 적이 있으면 지금 OS 값을 명시로 준다.
// shortcut: 그 뒤로는 앱이 켜진 동안 OS 테마를 바꿔도 제목 표시줄은 다시 켤 때까지 그대로다, 불편하다는 말이 나오면 matchMedia change를 듣는다
export function titleBarTheme(t: Theme, prd: boolean, last: Bar, osDark: boolean): Bar {
  if (prd) return 'light';
  if (t !== 'system') return t;
  return last === null ? null : osDark ? 'dark' : 'light';
}

let lastBar: Bar = null;

// 화면 색(data-theme)과 창 제목 표시줄(네이티브 테마)을 같이 맞춘다. 'system'이면 둘 다 OS를 따른다.
export function applyTheme(t: Theme) {
  if (t === 'system') delete document.documentElement.dataset.theme;
  else document.documentElement.dataset.theme = t;
  lastBar = titleBarTheme(t, document.documentElement.dataset.env === 'prd', lastBar, matchMedia('(prefers-color-scheme: dark)').matches);
  // getCurrentWindow는 브라우저에서 즉시 던져 .catch로 못 잡는다.
  if (isTauri()) getCurrentWindow().setTheme(lastBar).catch(() => {});
}

// 상단 바 해/달 버튼: 지금 보이는 테마의 반대로 바꿔 저장한다(시스템 설정에서 벗어남).
export function toggleTheme() {
  const t = savedTheme();
  const dark = t === 'dark' || (t === 'system' && matchMedia('(prefers-color-scheme: dark)').matches);
  saveTheme(dark ? 'light' : 'dark');
}

export function saveTheme(t: Theme) {
  try {
    if (t === 'system') localStorage.removeItem(KEY);
    else localStorage.setItem(KEY, t);
  } catch {}
  applyTheme(t);
}
