/**
 * MCP Tool: ui_playActions
 * Play back a recorded sequence of UI actions
 */

// biome-ignore lint/performance/noNamespaceImport: Node.js built-in module
import * as fs from 'node:fs';
import type { McpTool } from '../McpTool.js';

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

export interface PlayActionsArgs {
  /** Path to a recording JSON file saved by `ui_recordActions stop`. */
  filePath?: string;
  /** @deprecated Use filePath instead */
  actionsPath?: string;
  /** Inline array of actions to play (alternative to filePath). */
  actions?: RecordedAction[];
  /** Playback speed multiplier (default: 1.0, faster: 2.0, slower: 0.5). */
  speed?: number;
  /** Stop playback if an action fails (default: true). */
  stopOnError?: boolean;
}

/**
 * Implements the `ui_playActions` MCP tool.
 * Plays back a recorded sequence of UI actions by dispatching each action to its corresponding MCP tool.
 */
export class PlayActionsTool implements McpTool {
  readonly name = 'ui_playActions';
  readonly description = `Play back a recorded sequence of UI actions.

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
- Stopping on error or continuing`;
  readonly inputSchema = {
    type: 'object' as const,
    properties: {
      filePath: {
        type: 'string',
        description: 'Path to recording JSON file saved by ui_recordActions stop',
      },
      actions: {
        type: 'array',
        description: 'Inline array of actions to play',
        items: {
          type: 'object',
        },
      },
      speed: {
        type: 'number',
        description: 'Playback speed multiplier (default: 1.0, faster: 2.0, slower: 0.5)',
      },
      stopOnError: {
        type: 'boolean',
        description: 'Stop playback if an action fails (default: true)',
      },
    },
    required: [],
  };

  /**
   * MCP entry point — delegates to {@link executePlayActions}.
   * @param args - Raw arguments from the MCP client (validated against inputSchema).
   * @returns Tool result object with `success` boolean and data/error.
   */
  async execute(args: Record<string, unknown>): Promise<object> {
    return this.executePlayActions(args as unknown as PlayActionsArgs);
  }

  /**
   * Plays back a recorded sequence of UI actions by dispatching each to its corresponding MCP tool.
   * @param args - Typed play-actions arguments.
   * @returns Playback result with per-action outcomes or error.
   */
  // biome-ignore lint/complexity/noExcessiveCognitiveComplexity: action playback with file loading, per-action dispatch, and error handling
  async executePlayActions(args: PlayActionsArgs): Promise<object> {
    // Dynamic import to avoid circular dependency
    const { executeTool } = await import('../registry.js');

    const speed = args.speed || 1.0;
    const stopOnError = args.stopOnError !== false;

    try {
      let actions: RecordedAction[];

      if (args.filePath || args.actionsPath) {
        // biome-ignore lint/style/noNonNullAssertion: actionsPath is guaranteed defined when filePath is falsy (if condition ensures at least one is truthy)
        const resolvedPath = args.filePath ?? args.actionsPath!;
        const content = fs.readFileSync(resolvedPath, 'utf-8');
        const session = JSON.parse(content) as RecordingSession;
        actions = session.actions;
      } else if (args.actions) {
        actions = args.actions;
      } else {
        return {
          success: false,
          error: 'Either filePath or actions must be provided',
        };
      }

      if (actions.length === 0) {
        return {
          success: true,
          message: 'No actions to play',
          actionsExecuted: 0,
        };
      }

      const results: Array<{ index: number; action: string; success: boolean; error?: string }> =
        [];
      let lastTimestamp = 0;

      for (let i = 0; i < actions.length; i++) {
        const action = actions[i];

        // Wait for timing between actions
        if (action.timestamp > lastTimestamp) {
          const delay = (action.timestamp - lastTimestamp) / speed;
          // biome-ignore lint/performance/noAwaitInLoops: sequential action playback with timing
          await new Promise((resolve) => setTimeout(resolve, delay));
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
              (clickParams as Record<string, unknown>).x = (
                action as unknown as Record<string, unknown>
              ).x;
            }
            if (typeof (action as unknown as Record<string, unknown>).y === 'number') {
              (clickParams as Record<string, unknown>).y = (
                action as unknown as Record<string, unknown>
              ).y;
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
            await new Promise((resolve) => setTimeout(resolve, duration / speed));
            results.push({ index: i, action: action.type, success: true });
            continue;
          }
          default:
            results.push({
              index: i,
              action: action.type,
              success: false,
              error: `Unknown action type: ${action.type}`,
            });
            if (stopOnError) {
              return {
                success: false,
                error: `Unknown action type at index ${i}`,
                actionsExecuted: i,
                results,
              };
            }
            continue;
        }

        // Execute the action
        const result = (await executeTool(toolName, toolArgs)) as {
          success: boolean;
          error?: string;
        };

        results.push({
          index: i,
          action: action.type,
          success: result.success,
          error: result.error,
        });

        if (!result.success && stopOnError) {
          return {
            success: false,
            error: `Action failed at index ${i}: ${result.error}`,
            actionsExecuted: i + 1,
            results,
          };
        }
      }

      return {
        success: true,
        message: 'Playback completed',
        actionsExecuted: actions.length,
        results,
      };
    } catch (error: unknown) {
      const err = error as { message?: string };
      return {
        success: false,
        error: err.message || 'Playback failed',
      };
    }
  }
}
