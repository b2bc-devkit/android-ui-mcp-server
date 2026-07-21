import { Channel, invoke } from '@tauri-apps/api/core';
import type { AdbRuntime, BootstrapPayload, Snapshot } from './types.js';

export interface LivePreviewInfo {
  width: number;
  height: number;
}

export interface LivePreviewFrame {
  /// Base64-encoded raw H.264 NAL units.
  data: string;
}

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
      type: 'adbDownloadProgress';
      data: { stage: string; message: string; progress: number };
    }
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
    return invoke<T>('ui_command', { request: { operation, payload } });
  },

  getBootstrap(): Promise<BootstrapPayload> {
    return invoke<BootstrapPayload>('get_bootstrap');
  },

  getSnapshot(): Promise<Snapshot> {
    return invoke<Snapshot>('get_snapshot');
  },

  getAdbRuntime(): Promise<AdbRuntime> {
    return invoke<AdbRuntime>('get_adb_runtime');
  },

  listTools(): Promise<ToolSummary[]> {
    return invoke<ToolSummary[]>('list_tools');
  },

  commandText(operation: string, payload: Record<string, unknown> = {}): Promise<string> {
    return invoke<string>('ui_command', { request: { operation, payload } });
  },

  subscribeUiEvents(onEvent: (event: UiEvent) => void): Promise<void> {
    const channel = new Channel<UiEvent>();
    channel.onmessage = onEvent;
    return invoke('subscribe_ui_events', { channel });
  },

  requestShutdown(): Promise<void> {
    return invoke('request_app_shutdown');
  },

  startLivePreview(
    serial: string,
    onFrame: (frame: LivePreviewFrame) => void,
  ): Promise<LivePreviewInfo> {
    const channel = new Channel<LivePreviewFrame>();
    channel.onmessage = onFrame;
    return invoke<LivePreviewInfo>('start_live_preview', { serial, channel });
  },

  stopLivePreview(serial: string): Promise<void> {
    return invoke('stop_live_preview', { serial });
  },

  injectTouch(serial: string, input: TouchInput): Promise<void> {
    return invoke('inject_touch', { serial, input });
  },

  injectBack(serial: string): Promise<void> {
    return invoke('inject_back', { serial });
  },

  checkForUpdates(): Promise<UpdateInfo> {
    return invoke<UpdateInfo>('check_for_updates');
  },

  installUpdate(): Promise<void> {
    return invoke('install_update');
  },
};
