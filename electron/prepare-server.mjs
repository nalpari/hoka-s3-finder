// next build 결과를 앱에 넣을 폴더(.next/app-server) 하나로 모은다.
// standalone의 pnpm node_modules는 윈도우에서 junction(절대 경로)이라 다른 PC로 옮기면 깨진다: 실제 파일로 풀어 복사한다.
import { cpSync, existsSync, rmSync } from 'node:fs';

const out = '.next/app-server';
rmSync(out, { recursive: true, force: true });
cpSync('.next/standalone', out, { recursive: true, dereference: true });
cpSync('.next/static', `${out}/.next/static`, { recursive: true });
if (existsSync('public')) cpSync('public', `${out}/public`, { recursive: true });
console.log(`prepared ${out}`);
