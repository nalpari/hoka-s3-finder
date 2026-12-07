// Electron 메인: 앱 안의 Next 서버(standalone)를 127.0.0.1 빈 포트에 띄우고 창에서 연다.
import { app, BrowserWindow, dialog, shell, utilityProcess } from 'electron';
import net from 'node:net';
import path from 'node:path';

const serverDir = app.isPackaged
  ? path.join(process.resourcesPath, 'app-server')
  : path.join(import.meta.dirname, '..', '.next', 'app-server');

let server;

function freePort() {
  return new Promise((resolve, reject) => {
    const probe = net.createServer();
    probe.once('error', reject);
    probe.listen(0, '127.0.0.1', () => {
      const { port } = probe.address();
      probe.close(() => resolve(port));
    });
  });
}

async function waitForServer(url, timeoutMs = 30_000) {
  const until = Date.now() + timeoutMs;
  while (Date.now() < until) {
    try {
      await fetch(url);
      return;
    } catch {
      await new Promise(resolve => setTimeout(resolve, 200));
    }
  }
  throw new Error(`앱 서버가 ${timeoutMs / 1000}초 안에 뜨지 않았습니다: ${url}`);
}

async function start() {
  const port = await freePort();
  // HOSTNAME을 127.0.0.1로: 같은 네트워크의 다른 사람이 내 자격 증명으로 지우지 못하게.
  server = utilityProcess.fork(path.join(serverDir, 'server.js'), [], {
    cwd: serverDir,
    env: { ...process.env, NODE_ENV: 'production', PORT: String(port), HOSTNAME: '127.0.0.1' },
    stdio: 'inherit',
  });
  const url = `http://127.0.0.1:${port}`;
  await waitForServer(url);

  const win = new BrowserWindow({
    width: 1440,
    height: 900,
    title: 'HOKA S3 Finder',
    webPreferences: { nodeIntegration: false, contextIsolation: true },
  });
  // target="_blank" 링크(로그인 페이지 등)는 앱 창이 아니라 기본 브라우저로.
  win.webContents.setWindowOpenHandler(({ url: target }) => {
    if (/^https?:\/\//.test(target)) shell.openExternal(target);
    return { action: 'deny' };
  });
  await win.loadURL(url);
}

app.whenReady().then(start).catch(error => {
  dialog.showErrorBox('HOKA S3 Finder', String(error?.message ?? error));
  app.quit();
});

// 맥도 창을 모두 닫으면 끝낸다(서버가 남지 않게).
app.on('window-all-closed', () => app.quit());
app.on('quit', () => server?.kill());
