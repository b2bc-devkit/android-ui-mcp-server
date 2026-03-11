/**
 * MCP Tool: ui_recordActions / ui_playActions
 * Record and playback UI automation actions
 */

import * as fs from 'fs';
import * as path from 'path';
import * as os from 'os';

export interface RecordedAction {
  type: 'click' | 'tap' | 'swipe' | 'inputText' | 'pressKey' | 'wait';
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

export const recordActionsTool = {
  name: 'ui_recordActions',
  description: `Start or stop recording UI actions.

Commands:
- start: Begin a new recording session
- stop: End recording and save to file
- add: Add an action to current recording
- status: Check recording status

Recorded actions can be played back with ui_playActions.

Useful for:
- Creating reusable test flows
- Recording user journeys
- Generating automation scripts`,
  inputSchema: {
    type: 'object' as const,
    properties: {
      command: {
        type: 'string',
        enum: ['start', 'stop', 'add', 'status'],
        description: 'Recording command'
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
- Playing from a file (actionsPath)
- Playing from inline JSON (actions array)
- Speed adjustment
- Stopping on error or continuing`,
  inputSchema: {
    type: 'object' as const,
    properties: {
      actionsPath: {
        type: 'string',
        description: 'Path to recording JSON file'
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
  action?: {
    type: 'click' | 'tap' | 'swipe' | 'inputText' | 'pressKey' | 'wait';
    params: Record<string, unknown>;
  };
  outputPath?: string;
}

export interface PlayActionsArgs {
  actionsPath?: string;
  actions?: RecordedAction[];
  speed?: number;
  stopOnError?: boolean;
}

export async function executeRecordActions(args: RecordActionsArgs): Promise<object> {
  try {
    switch (args.command) {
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
        
        return {
          success: true,
          message: 'Recording started',
          sessionId: activeSession.id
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
        
        const outputPath = args.outputPath || 
          path.join(os.tmpdir(), `${session.id}.json`);
        
        fs.writeFileSync(outputPath, JSON.stringify(session, null, 2));
        
        return {
          success: true,
          message: 'Recording stopped and saved',
          sessionId: session.id,
          actionCount: session.actions.length,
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
          duration: Date.now() - activeSession.startTime
        };
      }
      
      default:
        return {
          success: false,
          error: `Unknown command: ${args.command}`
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
    
    if (args.actionsPath) {
      const content = fs.readFileSync(args.actionsPath, 'utf-8');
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
        case 'tap':
          toolName = 'ui_click';
          toolArgs = action.params || {};
          break;
        case 'swipe':
          toolName = 'ui_swipe';
          toolArgs = action.params || {};
          break;
        case 'inputText':
          toolName = 'ui_inputText';
          toolArgs = action.params || {};
          break;
        case 'pressKey':
          toolName = 'ui_pressKey';
          toolArgs = action.params || {};
          break;
        case 'wait':
          await new Promise(resolve => 
            setTimeout(resolve, (action.params.duration as number || 1000) / speed));
          results.push({ index: i, action: action.type, success: true });
          continue;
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
