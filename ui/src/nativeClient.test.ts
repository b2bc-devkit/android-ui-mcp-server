import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

type InvokeHandler = (command: string, args: Record<string, unknown>) => unknown;

// `vi.hoisted` ensures the mock state is available when `vi.mock` is hoisted
// to the top of the file by the Vitest transformer. Everything referenced
// inside the `vi.mock` factory must be defined inside `vi.hoisted`.
const mockState = vi.hoisted(() => {
  const invokeHandlers = new Map<
    string,
    (command: string, args: Record<string, unknown>) => unknown
  >();
  const invokeMock = vi.fn(async (command: string, args: Record<string, unknown> = {}) => {
    const handler = invokeHandlers.get(command);
    if (handler) return handler(command, args);
    return undefined;
  });
  // Minimal Channel stub — the real Tauri Channel is constructed by the
  // frontend and its `onmessage` is set by `subscribeUiEvents`. We only
  // need the class to exist so the import doesn't throw.
  class MockChannel<T = unknown> {
    onmessage: ((message: T) => void) | null = null;
    id = Math.floor(Math.random() * 1_000_000);
    toJSON() {
      return { id: this.id };
    }
  }
  return { invokeHandlers, invokeMock, MockChannel };
});

vi.mock('@tauri-apps/api/core', () => ({
  invoke: mockState.invokeMock,
  Channel: mockState.MockChannel,
}));

import { nativeClient } from './nativeClient.js';
import { EMPTY_WIZARD_PROGRESS, type BootstrapPayload } from './types.js';

function setInvokeHandler(command: string, handler: InvokeHandler): void {
  mockState.invokeHandlers.set(command, handler);
}

function clearInvokeHandlers(): void {
  mockState.invokeHandlers.clear();
  mockState.invokeMock.mockClear();
}

describe('nativeClient', () => {
  beforeEach(() => clearInvokeHandlers());
  afterEach(() => vi.restoreAllMocks());

  it('getBootstrap invokes get_bootstrap command', async () => {
    const fakePayload: BootstrapPayload = {
      qrImageDataUrl: 'data:image/png;base64,xxx',
      serviceName: 'svc',
      diagnostics: {
        phase: 'init',
        statusLevel: 'info',
        statusMessage: 'ok',
        elapsedMs: 0,
        timeoutMs: 0,
        logs: [],
        highlightConnectManual: false,
        showConnectStep: false,
        transport: null,
        pairingMethod: null,
        wizardProgress: EMPTY_WIZARD_PROGRESS,
        activeSessions: [],
        activeTools: [],
        aiAgents: [],
        toolProgress: [],
        uiAutomatorEnabled: true,
      },
    };
    setInvokeHandler('get_bootstrap', () => fakePayload);
    const result = await nativeClient.getBootstrap();
    expect(result).toEqual(fakePayload);
    expect(mockState.invokeMock).toHaveBeenCalledWith('get_bootstrap');
  });

  it('command wraps operation + payload into ui_command invoke', async () => {
    setInvokeHandler('ui_command', (_cmd, args) => {
      const req = args.request as { operation: string; payload: unknown };
      return { echo: req.operation, payload: req.payload };
    });
    const result = await nativeClient.command<{ echo: string; payload: unknown }>('screenshot', {
      serial: 'emulator-5554',
    });
    expect(result.echo).toBe('screenshot');
    expect(result.payload).toEqual({ serial: 'emulator-5554' });
  });

  it('subscribeUiEvents creates a Channel and invokes subscribe_ui_events', async () => {
    setInvokeHandler('subscribe_ui_events', () => undefined);
    const onEvent = vi.fn();
    await nativeClient.subscribeUiEvents(onEvent);
    expect(mockState.invokeMock).toHaveBeenCalledWith(
      'subscribe_ui_events',
      expect.objectContaining({ channel: expect.any(Object) }),
    );
  });

  it('app update methods invoke their ui_command operations', async () => {
    const status = {
      phase: 'readyToRestart',
      currentVersion: '3.0.0',
      availableVersion: '3.1.0',
      packageManager: 'homebrew',
    };
    setInvokeHandler('ui_command', (_cmd, args) => {
      const req = args.request as { operation: string };
      return req.operation === 'app_update.restart' ? { success: true } : status;
    });

    await expect(nativeClient.getAppUpdateStatus()).resolves.toEqual(status);
    await expect(nativeClient.checkAppUpdate()).resolves.toEqual(status);
    await expect(nativeClient.installAppUpdate()).resolves.toEqual(status);
    await expect(nativeClient.restartToUpdate()).resolves.toEqual({ success: true });

    expect(mockState.invokeMock).toHaveBeenNthCalledWith(1, 'ui_command', {
      request: { operation: 'app_update.status', payload: {} },
    });
    expect(mockState.invokeMock).toHaveBeenNthCalledWith(2, 'ui_command', {
      request: { operation: 'app_update.check', payload: {} },
    });
    expect(mockState.invokeMock).toHaveBeenNthCalledWith(3, 'ui_command', {
      request: { operation: 'app_update.install', payload: {} },
    });
    expect(mockState.invokeMock).toHaveBeenNthCalledWith(4, 'ui_command', {
      request: { operation: 'app_update.restart', payload: {} },
    });
  });

  it('requestShutdown invokes request_app_shutdown', async () => {
    setInvokeHandler('request_app_shutdown', () => undefined);
    await nativeClient.requestShutdown();
    expect(mockState.invokeMock).toHaveBeenCalledWith('request_app_shutdown');
  });

  it('injectTouch invokes inject_touch with serial + input', async () => {
    setInvokeHandler('inject_touch', (_cmd, args) => args);
    await nativeClient.injectTouch('emulator-5554', { action: 'down', x: 0.5, y: 0.25 });
    expect(mockState.invokeMock).toHaveBeenCalledWith('inject_touch', {
      serial: 'emulator-5554',
      input: { action: 'down', x: 0.5, y: 0.25 },
    });
  });
});
