/**
 * MCP Tool: ui_recordActions / ui_playActions
 * Record and playback UI automation actions
 */

import * as fs from 'fs';
import * as path from 'path';
import * as os from 'os';
import { spawn, type ChildProcess } from 'child_process';

function getAdbExecutable(): string {
  return process.env.ADB_EXECUTABLE?.trim() || (process.platform === 'win32' ? 'adb.exe' : 'adb');
}

export interface RecordedAction {
  type: 'click' | 'tap' | 'swipe' | 'scroll' | 'inputText' | 'pressKey' | 'key' | 'type' | 'wait';
  timestamp: number;
  params: Record<string, unknown>;
}

export interface RecordingSession {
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

// getevent parser state
interface GeteventParserState {
  sessionStart: number;
  pendingX: number | null;
  pendingY: number | null;
  pendingStartTime: number | null;
  touchDown: boolean;
  swipeStartX: number | null;
  swipeStartY: number | null;
  swipeStartTime: number | null;
}

function startPhysicalCapture(serial?: string): void {
  if (physicalCaptureProcess) return;

  const adb = getAdbExecutable();
  const sessionStart = Date.now();
  const adbArgs = serial ? ['-s', serial, 'shell', 'getevent', '-lt'] : ['shell', 'getevent', '-lt'];

  physicalActions = [];

  const state: GeteventParserState = {
    sessionStart,
    pendingX: null,
    pendingY: null,
    pendingStartTime: null,
    touchDown: false,
    swipeStartX: null,
    swipeStartY: null,
    swipeStartTime: null
  };

  const proc = spawn(adb, adbArgs, { stdio: ['ignore', 'pipe', 'ignore'], windowsHide: true });
  physicalCaptureProcess = proc;

  let lineBuf = '';
  proc.stdout?.on('data', (chunk: Buffer) => {
    lineBuf += chunk.toString('utf8');
    let nl: number;
    while ((nl = lineBuf.indexOf('\n')) !== -1) {
      const line = lineBuf.slice(0, nl).trim();
      lineBuf = lineBuf.slice(nl + 1);
      parseGeteventLine(line, state);
    }
  });

  proc.on('error', () => { /* ignore ENOENT / EPIPE */ });
  proc.on('exit', () => { physicalCaptureProcess = null; });
}

function parseGeteventLine(line: string, state: GeteventParserState): void {
  // Example format:
  // [   42.123456] /dev/input/event1: EV_ABS       ABS_MT_TRACKING_ID  00000001
  // [   42.123456] /dev/input/event1: EV_ABS       ABS_MT_POSITION_X    000001a0
  // [   42.123456] /dev/input/event1: EV_ABS       ABS_MT_POSITION_Y    000003d0
  // [   42.123456] /dev/input/event1: EV_SYN       SYN_REPORT           00000000
  const m = line.match(/EV_(\w+)\s+(\w+)\s+([0-9a-fA-F]+)/);
  if (!m) return;

  const [, evType, evCode, valHex] = m;
  const value = parseInt(valHex, 16);
  const tsMatch = line.match(/^\[\s*([\d.]+)\]/);
  const relMs = tsMatch ? Math.round(parseFloat(tsMatch[1]) * 1000) - state.sessionStart : 0;

  if (evType === 'ABS') {
    if (evCode === 'ABS_MT_POSITION_X' || evCode === 'ABS_X') {
      state.pendingX = value;
      if (!state.pendingStartTime) state.pendingStartTime = Math.max(0, relMs);
    } else if (evCode === 'ABS_MT_POSITION_Y' || evCode === 'ABS_Y') {
      state.pendingY = value;
    } else if (evCode === 'ABS_MT_TRACKING_ID') {
      if (value === 0xFFFFFFFF || value < 0) {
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
              params: { startX: state.swipeStartX, startY: state.swipeStartY, endX, endY, duration: Math.max(50, duration) }
            });
          } else {
            physicalActions.push({
              type: 'tap',
              timestamp: state.swipeStartTime ?? 0,
              params: { x: state.swipeStartX, y: state.swipeStartY }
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

function stopPhysicalCapture(): RecordedAction[] {
  if (physicalCaptureProcess) {
    physicalCaptureProcess.kill('SIGTERM');
    physicalCaptureProcess = null;
  }
  const captured = [...physicalActions];
  physicalActions = [];
  return captured;
}

export const recordActionsTool = {
  name: 'ui_recordActions',
  description: `Start or stop recording UI actions.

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
- Building automation scripts from manually logged API calls (add command)`,
  inputSchema: {
    type: 'object' as const,
    properties: {
      command: {
        type: 'string',
        enum: ['start', 'stop', 'add', 'status'],
        description: 'Recording command. Also accepted as top-level param name "action" (alias for "command").'
      },
      capturePhysical: {
        type: 'boolean',
        description: 'If true (start command), also record real screen touches and swipes via ADB getevent. Requires ADB shell access.'
      },
      action: {
        type: 'object',
        description: 'Action to add (required for "add" command)',
        properties: {
          type: { type: 'string', enum: ['click', 'tap', 'swipe', 'inputText', 'pressKey', 'wait'] },
          params: { type: 'object' }
        }
      },
      outputPath: {
        type: 'string',
        description: 'File path to save recording (for "stop" command)'
      },
      serial: {
        type: 'string',
        description: 'Optional device serial (used with capturePhysical to target a specific device)'
      }
    },
    required: ['command']
  }
};

export const playActionsTool = {
  name: 'ui_playActions',
  description: `Play back a recorded sequence of UI actions.

Supported action types:
- click / tap: Tap at {x, y} coordinates or {selector} element
- swipe: Swipe between coordinates {startX, startY, endX, endY, duration?}
- inputText: Type text {text, selector?}
- pressKey: Press a key {key}
- wait: Pause for {duration} ms

Supports:
- Playing from a file (filePath)
- Playing from inline JSON (actions array)
- Speed adjustment
- Stopping on error or continuing`,
  inputSchema: {
    type: 'object' as const,
    properties: {
      filePath: {
        type: 'string',
        description: 'Path to recording JSON file saved by ui_recordActions stop'
      },
      actions: {
        type: 'array',
        description: 'Inline array of actions to play',
        items: {
          type: 'object'
        }
      },
      speed: {
        type: 'number',
        description: 'Playback speed multiplier (default: 1.0, faster: 2.0, slower: 0.5)'
      },
      stopOnError: {
        type: 'boolean',
        description: 'Stop playback if an action fails (default: true)'
      }
    },
    required: []
  }
};

export interface RecordActionsArgs {
  command: 'start' | 'stop' | 'add' | 'status';
  capturePhysical?: boolean;
  serial?: string;
  action?: {
    type: 'click' | 'tap' | 'swipe' | 'inputText' | 'pressKey' | 'wait';
    params: Record<string, unknown>;
  };
  outputPath?: string;
}

export interface PlayActionsArgs {
  filePath?: string;
  /** @deprecated Use filePath instead */
  actionsPath?: string;
  actions?: RecordedAction[];
  speed?: number;
  stopOnError?: boolean;
}

export async function executeRecordActions(args: RecordActionsArgs): Promise<object> {
  // BUG-07: Accept 'action' string as alias for 'command' (e.g., { action: 'start' })
  const command: RecordActionsArgs['command'] =
    args.command ??
    (typeof (args as unknown as Record<string, unknown>).action === 'string'
      ? (args as unknown as Record<string, unknown>).action as RecordActionsArgs['command']
      : undefined)!;

  try {
    switch (command) {
      case 'start': {
        if (activeSession) {
          return {
            success: false,
            error: 'Recording already in progress'
          };
        }

        activeSession = {
          id: `recording_${Date.now()}`,
          startTime: Date.now(),
          actions: []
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
          capturePhysical: !!args.capturePhysical
        };
      }
      
      case 'stop': {
        if (!activeSession) {
          return {
            success: false,
            error: 'No active recording session'
          };
        }

        const session = activeSession;
        activeSession = null;

        // Merge physical touch events (if any) with programmatic actions
        const physicalEvts = stopPhysicalCapture();
        if (physicalEvts.length > 0) {
          session.actions = [...session.actions, ...physicalEvts]
            .sort((a, b) => a.timestamp - b.timestamp);
        }

        const outputPath = args.outputPath ||
          path.join(os.tmpdir(), `${session.id}.json`);

        fs.writeFileSync(outputPath, JSON.stringify(session, null, 2));

        return {
          success: true,
          message: 'Recording stopped and saved',
          sessionId: session.id,
          actionCount: session.actions.length,
          programmaticActions: session.actions.length - physicalEvts.length,
          physicalActions: physicalEvts.length,
          duration: Date.now() - session.startTime,
          outputPath
        };
      }
      
      case 'add': {
        if (!activeSession) {
          return {
            success: false,
            error: 'No active recording session. Start one first.'
          };
        }
        
        if (!args.action) {
          return {
            success: false,
            error: 'Action is required for "add" command'
          };
        }
        
        const action: RecordedAction = {
          type: args.action.type,
          timestamp: Date.now() - activeSession.startTime,
          params: args.action.params
        };
        
        activeSession.actions.push(action);
        
        return {
          success: true,
          message: 'Action added to recording',
          actionIndex: activeSession.actions.length - 1,
          action
        };
      }
      
      case 'status': {
        if (!activeSession) {
          return {
            success: true,
            recording: false,
            message: 'No active recording session'
          };
        }

        return {
          success: true,
          recording: true,
          sessionId: activeSession.id,
          actionCount: activeSession.actions.length,
          physicalCaptureActive: physicalCaptureProcess !== null,
          physicalActionsCaptured: physicalActions.length,
          duration: Date.now() - activeSession.startTime
        };
      }
      
      default:
        return {
          success: false,
          error: `Unknown command: ${command}`
        };
    }
  } catch (error: unknown) {
    const err = error as { message?: string };
    return {
      success: false,
      error: err.message || 'Recording operation failed'
    };
  }
}

export async function executePlayActions(args: PlayActionsArgs): Promise<object> {
  // Dynamic import to avoid circular dependency
  const { executeTool } = await import('../registry.js');
  
  const speed = args.speed || 1.0;
  const stopOnError = args.stopOnError !== false;
  
  try {
    let actions: RecordedAction[];
    
    if (args.filePath || args.actionsPath) {
      const resolvedPath = args.filePath ?? args.actionsPath!;
      const content = fs.readFileSync(resolvedPath, 'utf-8');
      const session = JSON.parse(content) as RecordingSession;
      actions = session.actions;
    } else if (args.actions) {
      actions = args.actions;
    } else {
      return {
        success: false,
        error: 'Either filePath or actions must be provided'
      };
    }
    
    if (actions.length === 0) {
      return {
        success: true,
        message: 'No actions to play',
        actionsExecuted: 0
      };
    }
    
    const results: Array<{ index: number; action: string; success: boolean; error?: string }> = [];
    let lastTimestamp = 0;
    
    for (let i = 0; i < actions.length; i++) {
      const action = actions[i];
      
      // Wait for timing between actions
      if (action.timestamp > lastTimestamp) {
        const delay = (action.timestamp - lastTimestamp) / speed;
        await new Promise(resolve => setTimeout(resolve, delay));
      }
      lastTimestamp = action.timestamp;
      
      // Map action type to tool name
      let toolName: string;
      let toolArgs: Record<string, unknown>;
      
      switch (action.type) {
        case 'click':
        case 'tap': {
          toolName = 'ui_click';
          // action.params may hold {selector}, but x/y live directly on the action
          const clickParams = action.params || {};
          // Merge top-level x/y from the action record itself (recorded format stores coords at root)
          if (typeof (action as unknown as Record<string, unknown>).x === 'number') {
            (clickParams as Record<string, unknown>).x = (action as unknown as Record<string, unknown>).x;
          }
          if (typeof (action as unknown as Record<string, unknown>).y === 'number') {
            (clickParams as Record<string, unknown>).y = (action as unknown as Record<string, unknown>).y;
          }
          toolArgs = clickParams;
          break;
        }
        case 'swipe':
        case 'scroll':
          toolName = 'ui_swipe';
          toolArgs = action.params || {};
          break;
        case 'inputText':
        case 'type':
          toolName = 'ui_inputText';
          toolArgs = action.params || {};
          break;
        case 'pressKey':
        case 'key':
          toolName = 'ui_pressKey';
          toolArgs = action.params || {};
          break;
        case 'wait': {
          const rawAction = action as unknown as Record<string, unknown>;
          const duration =
            (action.params?.duration as number | undefined) ??
            (rawAction.duration as number | undefined) ??
            1000;
          await new Promise(resolve => setTimeout(resolve, duration / speed));
          results.push({ index: i, action: action.type, success: true });
          continue;
        }
        default:
          results.push({ 
            index: i, 
            action: action.type, 
            success: false, 
            error: `Unknown action type: ${action.type}` 
          });
          if (stopOnError) {
            return {
              success: false,
              error: `Unknown action type at index ${i}`,
              actionsExecuted: i,
              results
            };
          }
          continue;
      }
      
      // Execute the action
      const result = await executeTool(toolName, toolArgs) as { success: boolean; error?: string };
      
      results.push({
        index: i,
        action: action.type,
        success: result.success,
        error: result.error
      });
      
      if (!result.success && stopOnError) {
        return {
          success: false,
          error: `Action failed at index ${i}: ${result.error}`,
          actionsExecuted: i + 1,
          results
        };
      }
    }
    
    return {
      success: true,
      message: 'Playback completed',
      actionsExecuted: actions.length,
      results
    };
  } catch (error: unknown) {
    const err = error as { message?: string };
    return {
      success: false,
      error: err.message || 'Playback failed'
    };
  }
}
