import { describe, expect, it } from 'vitest';
import { installerFilename, parseDebugFlag } from './finalizeTauri.mjs';

describe('finalizeTauri.installerFilename', () => {
  it('produces release naming for non-debug builds', () => {
    expect(installerFilename('3.0.0', false)).toBe('Android-UI-MCP-Server-Setup-3.0.0.exe');
  });

  it('produces debug naming with -Debug suffix', () => {
    expect(installerFilename('3.0.0', true)).toBe('Android-UI-MCP-Server-Setup-3.0.0-Debug.exe');
  });

  it('handles pre-release versions', () => {
    expect(installerFilename('3.1.0-rc.1', false)).toBe(
      'Android-UI-MCP-Server-Setup-3.1.0-rc.1.exe',
    );
  });

  it('handles semver build metadata', () => {
    expect(installerFilename('3.0.0+sha.abc', true)).toBe(
      'Android-UI-MCP-Server-Setup-3.0.0+sha.abc-Debug.exe',
    );
  });
});

describe('finalizeTauri.parseDebugFlag', () => {
  it('returns true when --debug is present', () => {
    expect(parseDebugFlag(['node', 'script.mjs', '--debug'])).toBe(true);
  });

  it('returns false when --debug is absent', () => {
    expect(parseDebugFlag(['node', 'script.mjs'])).toBe(false);
  });

  it('returns false for unrelated flags', () => {
    expect(parseDebugFlag(['--verbose', '--online'])).toBe(false);
  });

  it('does not match --debugger (prefix collision)', () => {
    expect(parseDebugFlag(['--debugger'])).toBe(false);
  });
});
