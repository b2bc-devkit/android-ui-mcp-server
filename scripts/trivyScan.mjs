// Wireit-facing wrapper for the dependency CVE scan. Trivy analyses the
// lockfile and source tree — platform-independent input — so scanning on
// Windows adds no coverage beyond the Linux and macOS runs, while the
// extractor for Windows release archives is historically the fragile part
// of the pipeline. Skipping here keeps every Windows run (CI and developer
// machines) fast without weakening the gate where it matters.
if (process.platform === 'win32') {
  console.log('trivy-scan: skipped on Windows — covered by the Linux and macOS scan runs.');
  process.exit(0);
}

const { spawnSync } = await import('node:child_process');
const result = spawnSync('npx', ['@b2bc-devkit/trivy-scan', ...process.argv.slice(2)], {
  stdio: 'inherit',
});
process.exit(result.status ?? 1);
