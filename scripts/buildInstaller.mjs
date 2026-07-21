import { spawnSync } from 'node:child_process';
import process from 'node:process';

function run(command, args) {
  const result = spawnSync(command, args, { stdio: 'inherit', shell: false });
  if (result.status !== 0) {
    process.exit(result.status ?? 1);
  }
}

if (process.platform !== 'win32') {
  console.log('[build:installer] Windows installer build skipped on non-Windows host.');
  process.exit(0);
}

run(process.execPath, ['scripts/packageApp.mjs']);
run('cargo', ['build', '--release', '--manifest-path', 'installer/src-tauri/Cargo.toml']);
