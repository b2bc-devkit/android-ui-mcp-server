import { Channel, invoke } from '@tauri-apps/api/core';
import { getCurrentWindow } from '@tauri-apps/api/window';
import type {
  AdbRuntime,
  AppUpdateStatus,
  BootstrapPayload,
  EmulatorAvd,
  Snapshot,
  WizardProgress,
} from './types.js';
import { debugLog } from './utils/debugLog.js';

export interface LivePreviewInfo {
  width: number;
  height: number;
}

/// Raw live-preview frame payload delivered over the native Tauri Channel.
/// The backend sends `InvokeResponseBody::Raw(Vec<u8>)`; depending on the
/// WebView runtime it arrives as `ArrayBuffer`, `Uint8Array`, or `number[]`.
/// Layout: `[kind, keyframe, ...annexB]` (kind 0 = config packet, 1 = data).
export type LivePreviewFrameData = ArrayBuffer | Uint8Array | number[];

export interface TouchInput {
  action: 'down' | 'move' | 'up' | 'cancel';
  x: number;
  y: number;
}

/// Stream-quality options for a live-preview session, mirroring
/// `ScrcpyStreamOptions` on the backend. All fields are applied at session
/// (re)start — changing any of them on a live preview restarts the stream.
export interface LivePreviewStreamOptions {
  /// Larger-dimension cap for the encoded video; 0 = original device size.
  maxSize: number;
  /// Frame-rate cap.
  maxFps: number;
  /// Encoder bit rate in bits per second.
  videoBitRate: number;
  /// Keep the device screen awake while streaming.
  stayAwake: boolean;
  /// Draw a visual indicator at touch points on the device.
  showTouches: boolean;
  /// Mirror the device clipboard to the host.
  clipboardAutosync: boolean;
  /// Share the host's internet/DNS with the emulator (best-effort at
  /// runtime, `-dns-server` on app-launched AVDs).
  shareHostInternet: boolean;
}

/// Mirrors the backend defaults (`ScrcpyStreamOptions::default`).
export const DEFAULT_LIVE_PREVIEW_OPTIONS: LivePreviewStreamOptions = {
  maxSize: 768,
  maxFps: 30,
  videoBitRate: 4_000_000,
  stayAwake: true,
  showTouches: true,
  clipboardAutosync: true,
  shareHostInternet: true,
};

export type UiEvent =
  | { type: 'snapshot'; data: { revision: number; snapshot: Snapshot } }
  | { type: 'adbRuntime'; data: { revision: number; runtime: AdbRuntime } }
  | { type: 'serverState'; data: { revision: number; state: string } }
  | { type: 'log'; data: { line: string } }
  | {
      type: 'emulatorsUpdate';
      data: { success: boolean; avds: EmulatorAvd[]; error?: string };
    }
  | {
      type: 'imageInstallProgress';
      data: {
        type: 'progress' | 'done' | 'error';
        package: string;
        line?: string;
        error?: string;
      };
    }
  | {
      type: 'wizardProgress';
      data: { revision: number; progress: WizardProgress };
    };

export interface ToolSummary {
  name: string;
  description: string;
}

export const nativeClient = {
  command<T>(operation: string, payload: Record<string, unknown> = {}): Promise<T> {
    debugLog(`[nativeClient] invoke ui_command: ${operation}`, payload);
    return invoke<T>('ui_command', { request: { operation, payload } });
  },

  getAppUpdateStatus(): Promise<AppUpdateStatus> {
    debugLog('[nativeClient] invoke ui_command: app_update.status');
    return invoke<AppUpdateStatus>('ui_command', {
      request: { operation: 'app_update.status', payload: {} },
    });
  },

  checkAppUpdate(): Promise<AppUpdateStatus> {
    debugLog('[nativeClient] invoke ui_command: app_update.check');
    return invoke<AppUpdateStatus>('ui_command', {
      request: { operation: 'app_update.check', payload: {} },
    });
  },

  installAppUpdate(): Promise<AppUpdateStatus> {
    debugLog('[nativeClient] invoke ui_command: app_update.install');
    return invoke<AppUpdateStatus>('ui_command', {
      request: { operation: 'app_update.install', payload: {} },
    });
  },

  restartToUpdate(): Promise<{ success: boolean }> {
    debugLog('[nativeClient] invoke ui_command: app_update.restart');
    return invoke<{ success: boolean }>('ui_command', {
      request: { operation: 'app_update.restart', payload: {} },
    });
  },

  uninstallApp(): Promise<{ success: boolean }> {
    debugLog('[nativeClient] invoke ui_command: app_update.uninstall');
    return invoke<{ success: boolean }>('ui_command', {
      request: { operation: 'app_update.uninstall', payload: {} },
    });
  },

  getBootstrap(): Promise<BootstrapPayload> {
    debugLog('[nativeClient] invoke get_bootstrap');
    return invoke<BootstrapPayload>('get_bootstrap');
  },

  getSnapshot(): Promise<Snapshot> {
    debugLog('[nativeClient] invoke get_snapshot');
    return invoke<Snapshot>('get_snapshot');
  },

  getAdbRuntime(): Promise<AdbRuntime> {
    debugLog('[nativeClient] invoke get_adb_runtime');
    return invoke<AdbRuntime>('get_adb_runtime');
  },

  listTools(): Promise<ToolSummary[]> {
    debugLog('[nativeClient] invoke list_tools');
    return invoke<ToolSummary[]>('list_tools');
  },

  commandText(operation: string, payload: Record<string, unknown> = {}): Promise<string> {
    debugLog(`[nativeClient] invoke ui_command (text): ${operation}`, payload);
    return invoke<string>('ui_command', { request: { operation, payload } });
  },

  subscribeUiEvents(onEvent: (event: UiEvent) => void): Promise<void> {
    debugLog('[nativeClient] invoke subscribe_ui_events');
    const channel = new Channel<UiEvent>();
    channel.onmessage = onEvent;
    return invoke('subscribe_ui_events', { channel });
  },

  requestShutdown(): Promise<void> {
    debugLog('[nativeClient] invoke request_app_shutdown');
    return invoke('request_app_shutdown');
  },

  /// Current native window handle — used by the custom titlebar chrome for
  /// dragging and the Windows min/max/close controls. Resolved lazily:
  /// `getCurrentWindow()` touches the Tauri runtime, which does not exist
  /// in unit-test (jsdom) module evaluation.
  appWindow(): ReturnType<typeof getCurrentWindow> {
    return getCurrentWindow();
  },

  startLivePreview(
    serial: string,
    onFrame: (frame: LivePreviewFrameData) => void,
  ): Promise<LivePreviewInfo> {
    debugLog(`[nativeClient] invoke start_live_preview: serial=${serial}`);
    // Raw binary channel (no base64): the backend sends InvokeResponseBody::Raw.
    const channel = new Channel<LivePreviewFrameData>();
    channel.onmessage = onFrame;
    return invoke<LivePreviewInfo>('start_live_preview', { serial, channel });
  },

  stopLivePreview(serial: string): Promise<void> {
    debugLog(`[nativeClient] invoke stop_live_preview: serial=${serial}`);
    return invoke('stop_live_preview', { serial });
  },

  injectTouch(serial: string, input: TouchInput): Promise<void> {
    return invoke('inject_touch', { serial, input });
  },

  injectBack(serial: string): Promise<void> {
    return invoke('inject_back', { serial });
  },

  injectHome(serial: string): Promise<void> {
    return invoke('inject_home', { serial });
  },

  injectAppSwitch(serial: string): Promise<void> {
    return invoke('inject_app_switch', { serial });
  },

  injectPower(serial: string): Promise<void> {
    return invoke('inject_power', { serial });
  },

  injectVolumeUp(serial: string): Promise<void> {
    return invoke('inject_volume_up', { serial });
  },

  injectVolumeDown(serial: string): Promise<void> {
    return invoke('inject_volume_down', { serial });
  },

  injectScreenshot(serial: string): Promise<void> {
    return invoke('inject_screenshot', { serial });
  },

  rotateDevice(serial: string): Promise<void> {
    return invoke('rotate_device', { serial });
  },

  screenOn(serial: string): Promise<void> {
    return invoke('screen_on', { serial });
  },

  screenOff(serial: string): Promise<void> {
    return invoke('screen_off', { serial });
  },

  requestKeyframe(serial: string): Promise<void> {
    return invoke('request_keyframe', { serial });
  },

  getLivePreviewOptions(serial: string): Promise<LivePreviewStreamOptions> {
    return invoke('get_live_preview_options', { serial });
  },

  /// Applies the given options (merged with the stored ones backend-side)
  /// and returns the effective values. Restarts the stream when live.
  setLivePreviewOptions(
    serial: string,
    options: Partial<LivePreviewStreamOptions>,
  ): Promise<LivePreviewStreamOptions> {
    return invoke('set_live_preview_options', { serial, options });
  },
};
