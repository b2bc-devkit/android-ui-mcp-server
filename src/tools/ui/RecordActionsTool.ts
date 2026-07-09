/**
 * MCP Tool: ui_recordActions
 * Record UI automation actions
 */

import { type ChildProcess, spawn } from 'node:child_process';
// biome-ignore lint/performance/noNamespaceImport: Node.js built-in module
import * as fs from 'node:fs';
// biome-ignore lint/performance/noNamespaceImport: Node.js built-in module
import * as os from 'node:os';
// biome-ignore lint/performance/noNamespaceImport: Node.js built-in module
import * as path from 'node:path';
import type { McpTool } from '../McpTool.js';

const GETEVENT_DATA_RE = /EV_(\w+)\s+(\w+)\s+([0-9a-fA-F]+)/;
const GETEVENT_TIMESTAMP_RE = /^\[\s*([\d.]+)\]/;

/**
 * Resolves the ADB executable path from the `ADB_EXECUTABLE` env var or falls back to the platform default.
 * @returns The ADB executable name or path.
 */
function getAdbExecutable(): string {
  return process.env.ADB_EXECUTABLE?.trim() || (process.platform === 'win32' ? 'adb.exe' : 'adb');
}

/** Represents a single recorded UI action with its type, timestamp, and parameters. */
interface RecordedAction {
  type: 'click' | 'tap' | 'swipe' | 'scroll' | 'inputText' | 'pressKey' | 'key' | 'type' | 'wait';
  timestamp: number;
  params: Record<string, unknown>;
}

/** Represents a full recording session with an id, start time, actions, and optional device info. */
interface RecordingSession {
  id: string;
  startTime: number;
  actions: RecordedAction[];
  deviceInfo?: {
    screenWidth: number;
    screenHeight: number;
    model: string;
  };
}

// In-memory storage for active recording session
let activeSession: RecordingSession | null = null;
let physicalCaptureProcess: ChildProcess | null = null;
let physicalActions: RecordedAction[] = [];

// getevent parser state — tracks partial touch coordinates and swipe detection across event lines.
interface GeteventParserState {
  /** Timestamp (ms relative to session start) when the capture began. */
  sessionStart: number;
  /** Pending X coordinate from the most recent ABS_MT_POSITION_X event. */
  pendingX: number | null;
  /** Pending Y coordinate from the most recent ABS_MT_POSITION_Y event. */
  pendingY: number | null;
  /** Timestamp of the first coordinate event in the current touch sequence. */
  pendingStartTime: number | null;
  /** Whether a finger is currently touching the screen. */
  touchDown: boolean;
  /** Starting X coordinate of the current swipe gesture. */
  swipeStartX: number | null;
  /** Starting Y coordinate of the current swipe gesture. */
  swipeStartY: number | null;
  /** Timestamp (ms relative to session start) when the current swipe began. */
  swipeStartTime: number | null;
}

/**
 * Starts a background `adb shell getevent -lt` process to capture real physical touch events.
 * Parses the output stream line-by-line and accumulates tap/swipe actions into {@link physicalActions}.
 * @param serial - Optional device serial to target a specific device.
 */
function startPhysicalCapture(serial?: string): void {
  if (physicalCaptureProcess) return;

  const adb = getAdbExecutable();
  const sessionStart = Date.now();
  const adbArgs = serial
    ? ['-s', serial, 'shell', 'getevent', '-lt']
    : ['shell', 'getevent', '-lt'];

  physicalActions = [];

  const state: GeteventParserState = {
    sessionStart,
    pendingX: null,
    pendingY: null,
    pendingStartTime: null,
    touchDown: false,
    swipeStartX: null,
    swipeStartY: null,
    swipeStartTime: null,
  };

  const proc = spawn(adb, adbArgs, { stdio: ['ignore', 'pipe', 'ignore'], windowsHide: true });
  physicalCaptureProcess = proc;

  let lineBuf = '';
  proc.stdout?.on('data', (chunk: Buffer) => {
    lineBuf += chunk.toString('utf8');
    let nl: number = lineBuf.indexOf('\n');
    while (nl !== -1) {
      const line = lineBuf.slice(0, nl).trim();
      lineBuf = lineBuf.slice(nl + 1);
      parseGeteventLine(line, state);
      nl = lineBuf.indexOf('\n');
    }
  });

  proc.on('error', () => {
    /* ignore ENOENT / EPIPE */
  });
  proc.on('exit', () => {
    physicalCaptureProcess = null;
  });
}

/**
 * Parses a single `getevent -lt` output line and updates the parser state.
 * Detects touch-down, touch-up (committing a tap or swipe), and SYN_REPORT events.
 * @param line - A single line from `adb shell getevent -lt` output.
 * @param state - Mutable parser state tracking the current touch sequence.
 */
// biome-ignore lint/complexity/noExcessiveCognitiveComplexity: getevent line parser with touch-down/up tracking and tap/swipe detection
function parseGeteventLine(line: string, state: GeteventParserState): void {
  // Example format:
  // [   42.123456] /dev/input/event1: EV_ABS       ABS_MT_TRACKING_ID  00000001
  // [   42.123456] /dev/input/event1: EV_ABS       ABS_MT_POSITION_X    000001a0
  // [   42.123456] /dev/input/event1: EV_ABS       ABS_MT_POSITION_Y    000003d0
  // [   42.123456] /dev/input/event1: EV_SYN       SYN_REPORT           00000000
  const m = line.match(GETEVENT_DATA_RE);
  if (!m) return;

  const [, evType, evCode, valHex] = m;
  const value = parseInt(valHex, 16);
  const tsMatch = line.match(GETEVENT_TIMESTAMP_RE);
  const relMs = tsMatch ? Math.round(parseFloat(tsMatch[1]) * 1000) - state.sessionStart : 0;

  if (evType === 'ABS') {
    if (evCode === 'ABS_MT_POSITION_X' || evCode === 'ABS_X') {
      state.pendingX = value;
      if (!state.pendingStartTime) state.pendingStartTime = Math.max(0, relMs);
    } else if (evCode === 'ABS_MT_POSITION_Y' || evCode === 'ABS_Y') {
      state.pendingY = value;
    } else if (evCode === 'ABS_MT_TRACKING_ID') {
      if (value === 0xffffffff || value < 0) {
        // Touch up — commit swipe if we moved, or tap
        if (state.touchDown && state.swipeStartX !== null && state.swipeStartY !== null) {
          const endX = state.pendingX ?? state.swipeStartX;
          const endY = state.pendingY ?? state.swipeStartY;
          const dx = Math.abs(endX - state.swipeStartX);
          const dy = Math.abs(endY - state.swipeStartY);
          const duration = state.pendingStartTime !== null ? relMs - state.pendingStartTime : 100;

          if (dx > 15 || dy > 15) {
            physicalActions.push({
              type: 'swipe',
              timestamp: state.swipeStartTime ?? 0,
              params: {
                startX: state.swipeStartX,
                startY: state.swipeStartY,
                endX,
                endY,
                duration: Math.max(50, duration),
              },
            });
          } else {
            physicalActions.push({
              type: 'tap',
              timestamp: state.swipeStartTime ?? 0,
              params: { x: state.swipeStartX, y: state.swipeStartY },
            });
          }
        }
        state.touchDown = false;
        state.swipeStartX = null;
        state.swipeStartY = null;
        state.swipeStartTime = null;
      } else {
        // Touch down
        state.touchDown = true;
        state.swipeStartTime = Math.max(0, relMs);
      }
    }
  } else if (evType === 'SYN' && evCode === 'SYN_REPORT') {
    if (state.touchDown && state.pendingX !== null && state.pendingY !== null) {
      if (state.swipeStartX === null) {
        state.swipeStartX = state.pendingX;
        state.swipeStartY = state.pendingY;
      }
    }
  }
}

/**
 * Stops the physical touch capture process and returns the accumulated actions.
 * @returns Array of recorded physical touch actions (taps and swipes).
 */
function stopPhysicalCapture(): RecordedAction[] {
  if (physicalCaptureProcess) {
    physicalCaptureProcess.kill('SIGTERM');
    physicalCaptureProcess = null;
  }
  const captured = [...physicalActions];
  physicalActions = [];
  return captured;
}

export interface RecordActionsArgs {
  /** Recording command: 'start', 'stop', 'add', or 'status'. */
  command: 'start' | 'stop' | 'add' | 'status';
  /** If true (start command), also record real screen touches via ADB getevent. */
  capturePhysical?: boolean;
  /** Optional device serial (used with capturePhysical to target a specific device). */
  serial?: string;
  /** Action to add to the recording (required for the 'add' command). */
  action?: {
    type: 'click' | 'tap' | 'swipe' | 'inputText' | 'pressKey' | 'wait';
    params: Record<string, unknown>;
  };
  /** File path to save the recording (for the 'stop' command). */
  outputPath?: string;
}

/**
 * Implements the `ui_recordActions` MCP tool.
 * Records UI automation actions — either programmatic (via the 'add' command) or physical touches (via getevent).
 */
export class RecordActionsTool implements McpTool {
  readonly name = 'ui_recordActions';
  readonly description = `Start or stop recording UI actions.

IMPORTANT: Physical touch recording (capturePhysical: true) captures ONLY real finger touches on the physical screen via ADB getevent. MCP API calls such as ui_click, ui_swipe, ui_inputText, ui_pressKey etc. are NOT recorded by this mechanism — they bypass getevent entirely.

To record MCP API-level actions, use command: "add" after each call to manually log the action into the current session.

Commands:
- start: Begin a new recording session. Set capturePhysical: true to also record real screen touches via getevent.
- stop: End recording and save to file. Physical touch events (if any) are merged with programmatic actions.
- add: Add a programmatic MCP action to current recording (these are not auto-captured)
- status: Check recording status

Recorded actions can be played back with ui_playActions.

Useful for:
- Creating reusable test flows
- Recording real user touch journeys (capturePhysical: true)
- Building automation scripts from manually logged API calls (add command)`;
  readonly inputSchema = {
    type: 'object' as const,
    properties: {
      command: {
        type: 'string',
        enum: ['start', 'stop', 'add', 'status'],
        description:
          'Recording command. Also accepted as top-level param name "action" (alias for "command").',
      },
      capturePhysical: {
        type: 'boolean',
        description:
          'If true (start command), also record real screen touches and swipes via ADB getevent. Requires ADB shell access.',
      },
      action: {
        type: 'object',
        description: 'Action to add (required for "add" command)',
        properties: {
          type: {
            type: 'string',
            enum: ['click', 'tap', 'swipe', 'inputText', 'pressKey', 'wait'],
          },
          params: { type: 'object' },
        },
      },
      outputPath: {
        type: 'string',
        description: 'File path to save recording (for "stop" command)',
      },
      serial: {
        type: 'string',
        description:
          'Optional device serial (used with capturePhysical to target a specific device)',
      },
    },
    required: ['command'],
  };

  /**
   * MCP entry point — delegates to {@link executeRecordActions}.
   * @param args - Raw arguments from the MCP client (validated against inputSchema).
   * @returns Tool result object with `success` boolean and data/error.
   */
  async execute(args: Record<string, unknown>): Promise<object> {
    return this.executeRecordActions(args as unknown as RecordActionsArgs);
  }

  /**
   * Executes a recording command (start, stop, add, or status).
   * @param args - Typed record-actions arguments.
   * @returns Recording result or error.
   */
  async executeRecordActions(args: RecordActionsArgs): Promise<object> {
    // BUG-07: Accept 'action' string as alias for 'command' (e.g., { action: 'start' })
    const command: RecordActionsArgs['command'] | undefined =
      args.command ??
      (typeof (args as unknown as Record<string, unknown>).action === 'string'
        ? ((args as unknown as Record<string, unknown>).action as RecordActionsArgs['command'])
        : undefined);

    try {
      switch (command) {
        case 'start': {
          if (activeSession) {
            return {
              success: false,
              error: 'Recording already in progress',
            };
          }

          activeSession = {
            id: `recording_${Date.now()}`,
            startTime: Date.now(),
            actions: [],
          };

          if (args.capturePhysical) {
            startPhysicalCapture(args.serial);
          }

          return {
            success: true,
            message: args.capturePhysical
              ? 'Recording started with physical touch capture (getevent)'
              : 'Recording started',
            sessionId: activeSession.id,
            capturePhysical: !!args.capturePhysical,
          };
        }

        case 'stop': {
          if (!activeSession) {
            return {
              success: false,
              error: 'No active recording session',
            };
          }

          const session = activeSession;
          activeSession = null;

          // Merge physical touch events (if any) with programmatic actions
          const physicalEvts = stopPhysicalCapture();
          if (physicalEvts.length > 0) {
            session.actions = [...session.actions, ...physicalEvts].sort(
              (a, b) => a.timestamp - b.timestamp,
            );
          }

          const outputPath = args.outputPath || path.join(os.tmpdir(), `${session.id}.json`);

          fs.writeFileSync(outputPath, JSON.stringify(session, null, 2));

          return {
            success: true,
            message: 'Recording stopped and saved',
            sessionId: session.id,
            actionCount: session.actions.length,
            programmaticActions: session.actions.length - physicalEvts.length,
            physicalActions: physicalEvts.length,
            duration: Date.now() - session.startTime,
            outputPath,
          };
        }

        case 'add': {
          if (!activeSession) {
            return {
              success: false,
              error: 'No active recording session. Start one first.',
            };
          }

          if (!args.action) {
            return {
              success: false,
              error: 'Action is required for "add" command',
            };
          }

          const action: RecordedAction = {
            type: args.action.type,
            timestamp: Date.now() - activeSession.startTime,
            params: args.action.params,
          };

          activeSession.actions.push(action);

          return {
            success: true,
            message: 'Action added to recording',
            actionIndex: activeSession.actions.length - 1,
            action,
          };
        }

        case 'status': {
          if (!activeSession) {
            return {
              success: true,
              recording: false,
              message: 'No active recording session',
            };
          }

          return {
            success: true,
            recording: true,
            sessionId: activeSession.id,
            actionCount: activeSession.actions.length,
            physicalCaptureActive: physicalCaptureProcess !== null,
            physicalActionsCaptured: physicalActions.length,
            duration: Date.now() - activeSession.startTime,
          };
        }

        default:
          return {
            success: false,
            error: `Unknown command: ${command}`,
          };
      }
    } catch (error: unknown) {
      const err = error as { message?: string };
      return {
        success: false,
        error: err.message || 'Recording operation failed',
      };
    }
  }
}
