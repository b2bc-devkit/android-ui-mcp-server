// Wireit-facing wrapper for the dependency CVE scan. Trivy analyses the
// lockfile and source tree — platform-independent input — so the scan only
// needs to run once per change, not on every machine that builds.
//
// Two skip cases:
//  - Windows: the scan adds no coverage beyond the Linux/macOS runs and the
//    Windows release-archive extraction was historically the fragile part of
//    the install pipeline.
//  - CI: the workflow runs the official aquasecurity/trivy-action as a
//    dedicated blocking gate, so scanning inside the build would duplicate
//    it and couple CI to the very tool being scanned.
// Local developer runs on macOS/Linux still scan for real.
if (process.platform === 'win32') {
  console.log('trivy-scan: skipped on Windows — covered by the Linux and macOS scan runs.');
  process.exit(0);
}
if (process.env.CI) {
  console.log('trivy-scan: skipped in CI — the aquasecurity/trivy-action gate job covers it.');
  process.exit(0);
}

const { spawnSync } = await import('node:child_process');
const result = spawnSync('npx', ['@b2bc-devkit/trivy-scan', ...process.argv.slice(2)], {
  stdio: 'inherit',
});
process.exit(result.status ?? 1);
