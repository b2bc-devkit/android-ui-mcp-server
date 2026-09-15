import { Channel, invoke } from '@tauri-apps/api/core';
import type { AdbRuntime, BootstrapPayload, Snapshot } from './types.js';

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

export interface EmulatorAvd {
  id: string;
  name: string;
  path?: string;
  target?: string;
  apiLevel?: string;
  tag?: string;
  tagAbi?: string;
  abi?: string;
  skin?: string;
  sdcard?: string;
}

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
    };

export interface ToolSummary {
  name: string;
  description: string;
}

export interface UpdateInfo {
  available: boolean;
  version: string;
  publishedAt: string;
  body: string;
}

export const nativeClient = {
  command<T>(operation: string, payload: Record<string, unknown> = {}): Promise<T> {
    console.debug(`[nativeClient] invoke ui_command: ${operation}`, payload);
    return invoke<T>('ui_command', { request: { operation, payload } });
  },

  getBootstrap(): Promise<BootstrapPayload> {
    console.debug('[nativeClient] invoke get_bootstrap');
    return invoke<BootstrapPayload>('get_bootstrap');
  },

  getSnapshot(): Promise<Snapshot> {
    console.debug('[nativeClient] invoke get_snapshot');
    return invoke<Snapshot>('get_snapshot');
  },

  getAdbRuntime(): Promise<AdbRuntime> {
    console.debug('[nativeClient] invoke get_adb_runtime');
    return invoke<AdbRuntime>('get_adb_runtime');
  },

  listTools(): Promise<ToolSummary[]> {
    console.debug('[nativeClient] invoke list_tools');
    return invoke<ToolSummary[]>('list_tools');
  },

  commandText(operation: string, payload: Record<string, unknown> = {}): Promise<string> {
    console.debug(`[nativeClient] invoke ui_command (text): ${operation}`, payload);
    return invoke<string>('ui_command', { request: { operation, payload } });
  },

  subscribeUiEvents(onEvent: (event: UiEvent) => void): Promise<void> {
    console.debug('[nativeClient] invoke subscribe_ui_events');
    const channel = new Channel<UiEvent>();
    channel.onmessage = onEvent;
    return invoke('subscribe_ui_events', { channel });
  },

  requestShutdown(): Promise<void> {
    console.debug('[nativeClient] invoke request_app_shutdown');
    return invoke('request_app_shutdown');
  },

  startLivePreview(
    serial: string,
    onFrame: (frame: LivePreviewFrameData) => void,
  ): Promise<LivePreviewInfo> {
    console.debug(`[nativeClient] invoke start_live_preview: serial=${serial}`);
    // Raw binary channel (no base64): the backend sends InvokeResponseBody::Raw.
    const channel = new Channel<LivePreviewFrameData>();
    channel.onmessage = onFrame;
    return invoke<LivePreviewInfo>('start_live_preview', { serial, channel });
  },

  stopLivePreview(serial: string): Promise<void> {
    console.debug(`[nativeClient] invoke stop_live_preview: serial=${serial}`);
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

  checkForUpdates(): Promise<UpdateInfo> {
    console.debug('[nativeClient] invoke check_for_updates');
    return invoke<UpdateInfo>('check_for_updates');
  },

  installUpdate(): Promise<void> {
    console.debug('[nativeClient] invoke install_update');
    return invoke('install_update');
  },
};
