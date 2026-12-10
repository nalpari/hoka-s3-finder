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

// 화면 색(data-theme)과 창 제목 표시줄(네이티브 테마)을 같이 맞춘다. 'system'이면 둘 다 OS를 따른다.
// shortcut: 윈도우에서 다크 → 시스템(라이트)으로 바로 바꾸면 제목 표시줄만 앱을 다시 켤 때까지 어둡게 남는다(setTheme(null)이 다시 그리지 않음), 불편하다는 말이 나오면 OS 테마를 Rust에서 읽어 명시 값으로 넘긴다
export function applyTheme(t: Theme) {
  if (t === 'system') delete document.documentElement.dataset.theme;
  else document.documentElement.dataset.theme = t;
  getCurrentWindow().setTheme(t === 'system' ? null : t).catch(() => {});
}

export function saveTheme(t: Theme) {
  try {
    if (t === 'system') localStorage.removeItem(KEY);
    else localStorage.setItem(KEY, t);
  } catch {}
  applyTheme(t);
}
