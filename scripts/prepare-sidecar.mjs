// Builds what the desktop bundle packages from this revision: the frontend
// assets in public/build and the Terra server binary, copied to
// src-tauri/binaries/terra-server-<target>[.exe], where Tauri expects its
// sidecar. Node runs it the same way on macOS and Windows, and it can build
// the Windows sidecar on a Mac (see docs/desktop.md).
//
// Tauri runs it before `tauri dev` (debug) and `tauri build` (release), and
// passes the target triple in TAURI_ENV_TARGET_TRIPLE.
//
// Usage: node scripts/prepare-sidecar.mjs [debug|release]

import { execSync } from 'node:child_process';
import { copyFileSync, mkdirSync, rmSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = join(dirname(fileURLToPath(import.meta.url)), '..');
const profile = process.argv[2] === 'debug' ? 'debug' : 'release';

const run = (command) => execSync(command, { cwd: root, stdio: 'inherit' });

const target =
    process.env.TAURI_ENV_TARGET_TRIPLE ||
    /^host: (.+)$/m.exec(execSync('rustc -vV', { cwd: root, encoding: 'utf8' }))[1].trim();

// A leftover hot file would point the packaged pages at a Vite dev server.
rmSync(join(root, 'public', 'hot'), { force: true });
run('npm run build');

// Building for Windows from macOS or Linux links with Microsoft's libraries
// through cargo-xwin, as `tauri build --runner cargo-xwin` does for the app.
const crossWindows = target.endsWith('windows-msvc') && process.platform !== 'win32';
const cargo = crossWindows ? 'cargo xwin build' : 'cargo build';

run(
    `${cargo} --locked --bin terra --target ${target}${profile === 'release' ? ' --release' : ''}`,
);

const exe = target.includes('windows') ? '.exe' : '';
mkdirSync(join(root, 'src-tauri', 'binaries'), { recursive: true });
copyFileSync(
    join(root, 'target', target, profile, `terra${exe}`),
    join(root, 'src-tauri', 'binaries', `terra-server-${target}${exe}`),
);

console.log(`Prepared terra-server-${target}${exe} (${profile}) and public/build.`);
