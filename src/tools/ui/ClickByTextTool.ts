/**
 * MCP Tool: ui_clickByText
 * Click a UI element by matching its visible text.
 */

import { getAdbClient } from '../../adb/adbClient.js';
import { getUiAutomatorBridge } from '../../ui/uiAutomatorBridge.js';
import { flattenUiTree } from '../../ui/xmlParser.js';
import type { McpTool } from '../McpTool.js';

export interface ClickByTextArgs {
  /** Text to match against the element's `text` or `contentDescription` attribute. */
  text: string;
  /** If true (default), text must match exactly; if false, partial/substring match is used. */
  exactMatch?: boolean;
  /** Also search in `contentDescription` / accessibility label (default: true). */
  useContentDesc?: boolean;
  /** Only match elements marked as `clickable` (default: true; auto-relaxed if no clickable match found). */
  clickableOnly?: boolean;
  /** Optional device serial when multiple devices are connected. */
  serial?: string;
}

/**
 * Implements the `ui_clickByText` MCP tool.
 * Finds a native UI element by matching its visible text (or content description)
 * and taps its center point via ADB.
 */
export class ClickByTextTool implements McpTool {
  readonly name = 'ui_clickByText';
  readonly description = `Click a native UI element by matching its visible text.

Finds the first element whose text (or content description) matches the given value and taps its center point.

Useful for:
- Clicking buttons by their label
- Tapping menu items
- Selecting list entries`;
  readonly inputSchema = {
    type: 'object' as const,
    properties: {
      text: {
        type: 'string',
        description: 'Text to match (exact by default)',
      },
      exactMatch: {
        type: 'boolean',
        description: 'If true (default), text must match exactly. If false, partial match is used.',
      },
      useContentDesc: {
        type: 'boolean',
        description: 'Also search in contentDescription / accessibility label (default: true)',
      },
      clickableOnly: {
        type: 'boolean',
        description: 'Only match elements that are marked as clickable (default: true)',
      },
      serial: {
        type: 'string',
        description: 'Optional device serial when multiple devices are connected',
      },
    },
    required: ['text'],
  };

  /**
   * MCP entry point — delegates to {@link executeClickByText}.
   * @param args - Raw arguments from the MCP client (validated against inputSchema).
   * @returns Tool result object with `success` boolean and data/error.
   */
  async execute(args: Record<string, unknown>): Promise<object> {
    return this.executeClickByText(args as unknown as ClickByTextArgs);
  }

  /**
   * Performs the click-by-text operation on the device.
   * Dumps the UI tree, flattens it, filters by text/content-desc match and clickability,
   * then taps the center of the first matching element via ADB.
   * Auto-retries without the clickable filter if no clickable match is found and the
   * filter was not explicitly requested by the caller.
   * @param args - Typed click-by-text arguments.
   * @returns Click result with element info and coordinates, or error with suggestions.
   */
  async executeClickByText(args: ClickByTextArgs): Promise<object> {
    if (!args.text) {
      return { success: false, error: 'text parameter cannot be empty', errorCode: 'INVALID_ARGS' };
    }

    const bridge = getUiAutomatorBridge();
    const adb = getAdbClient(args.serial);

    const exactMatch = args.exactMatch !== false;
    const useContentDesc = args.useContentDesc !== false;
    const clickableOnlyExplicit = args.clickableOnly !== undefined;
    const clickableOnly = args.clickableOnly !== false;

    try {
      bridge.clearCache();
      const tree = await bridge.getUiTree();
      const flat = flattenUiTree(tree.nodes);

      const matches = flat.filter((node) => {
        const textMatch = exactMatch ? node.text === args.text : node.text.includes(args.text);
        const descMatch =
          useContentDesc &&
          (exactMatch ? node.contentDesc === args.text : node.contentDesc.includes(args.text));
        const textOk = textMatch || descMatch;
        if (!textOk) return false;
        if (clickableOnly && !node.clickable) return false;
        return true;
      });

      if (matches.length === 0) {
        // When clickableOnly was used as default (not explicitly set), auto-retry without restriction
        const allMatches = flat.filter((node) => {
          const textMatch = exactMatch ? node.text === args.text : node.text.includes(args.text);
          const descMatch =
            useContentDesc &&
            (exactMatch ? node.contentDesc === args.text : node.contentDesc.includes(args.text));
          return textMatch || descMatch;
        });

        if (!clickableOnlyExplicit && allMatches.length > 0) {
          // Auto-retry: click the non-clickable element anyway
          const target = allMatches[0];
          const { x, y } = target.center;
          const result = await adb.tap(x, y);
          return {
            success: result.success,
            message: result.success
              ? `Clicked "${args.text}" at (${x}, ${y}) [auto-retry: clickableOnly relaxed]`
              : result.error,
            retriedWithClickableOnly: true,
            element: {
              text: target.text,
              contentDesc: target.contentDesc,
              className: target.className,
              resourceId: target.resourceId,
              bounds: target.bounds,
              center: target.center,
              clickable: target.clickable,
            },
            matchCount: allMatches.length,
          };
        }

        const sample = [...new Set(flat.map((n) => n.text).filter(Boolean))].slice(0, 10);
        return {
          success: false,
          error: `No ${clickableOnly ? 'clickable ' : ''}element found with text: "${args.text}"`,
          errorCode: 'ELEMENT_NOT_FOUND',
          suggestion:
            clickableOnly && allMatches.length > 0
              ? `Found ${allMatches.length} non-clickable element(s) with this text. Try clickableOnly: false.`
              : `Check element text or use ui_findElements to explore. Sample texts: ${sample.join(', ')}`,
          availableTexts: sample,
        };
      }

      const target = matches[0];
      const { x, y } = target.center;

      // Use adb tap instead of bridge click to avoid UI hierarchy re-parse
      const result = await adb.tap(x, y);

      return {
        success: result.success,
        message: result.success ? `Clicked "${args.text}" at (${x}, ${y})` : result.error,
        element: {
          text: target.text,
          contentDesc: target.contentDesc,
          className: target.className,
          resourceId: target.resourceId,
          bounds: target.bounds,
          center: target.center,
        },
        matchCount: matches.length,
      };
    } catch (error: unknown) {
      const err = error as { message?: string };
      return {
        success: false,
        error: err.message || 'Click by text failed',
        errorCode: 'CLICK_ERROR',
      };
    }
  }
}
