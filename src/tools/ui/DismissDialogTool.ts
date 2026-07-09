/**
 * MCP Tool: ui_dismissDialog
 * Automatically find and click a dismissal button in the current dialog/popup.
 */

import { getAdbClient } from '../../adb/adbClient.js';
import { getUiAutomatorBridge } from '../../ui/uiAutomatorBridge.js';
import { flattenUiTree } from '../../ui/xmlParser.js';
import type { McpTool } from '../McpTool.js';

// Ordered list of button labels to try — most permissive first
const DIALOG_ACCEPT_LABELS = [
  'Allow',
  'Allow all the time',
  'Allow only while using the app',
  'Always',
  'Always allow',
  'Grant',
  'Accept',
  'Agree',
  'OK',
  'Ok',
  'Yes',
  'Confirm',
  'Continue',
  'Proceed',
  'Done',
  'Got it',
  'Next',
  'Install',
  'Update',
  'Enable',
  'Turn on',
  'Activate',
];

const DIALOG_REJECT_LABELS = [
  'Deny',
  "Don't allow",
  'Decline',
  'Reject',
  'No',
  'Cancel',
  'Skip',
  'Dismiss',
  'Not now',
  'Maybe later',
  'Close',
];

export interface DismissDialogArgs {
  /** Whether to click the "accept" button (Allow/OK/Grant) or the "reject" button (Deny/Cancel). Default: 'accept'. */
  action?: 'accept' | 'reject';
  /** Optional custom button labels to search for, checked before built-in label lists. */
  customLabels?: string[];
  /** Exact button label to match (case-insensitive). When provided, only this label is searched. */
  buttonLabel?: string;
  /** Optional device serial when multiple devices are connected. */
  serial?: string;
}

/**
 * Implements the `ui_dismissDialog` MCP tool.
 * Automatically finds and clicks a dismissal button in the current dialog or permission popup
 * by scanning the UI hierarchy for matching button labels.
 */
export class DismissDialogTool implements McpTool {
  readonly name = 'ui_dismissDialog';
  readonly description = `Automatically find and click a button in a dialog or permission popup.

By default dismisses with the "accept" action (Allow, OK, Grant, etc.).
Use action: "reject" to click the negative button (Deny, Cancel, etc.).

For non-English UIs or unusual labels, use buttonLabel:"Zezwól" (or any locale) to
match exactly that label only — built-in label lists are skipped when buttonLabel is set.

Useful for:
- Granting runtime permission popups automatically
- Accepting system dialogs (e.g. battery optimization, notifications)
- Clicking "OK" on alert dialogs
- Skipping update nags
- Dismissing dialogs in non-English apps via buttonLabel

The tool searches the current UI hierarchy for matching button labels in order
of preference and clicks the first one found.`;
  readonly inputSchema = {
    type: 'object' as const,
    properties: {
      action: {
        type: 'string',
        enum: ['accept', 'reject'],
        description:
          '"accept" clicks Allow/OK/Grant/etc. (default). "reject" clicks Deny/Cancel/etc.',
      },
      customLabels: {
        type: 'array',
        items: { type: 'string' },
        description:
          'Optional list of custom button labels to search for (checked before built-in labels)',
      },
      buttonLabel: {
        type: 'string',
        description:
          'Exact button label to match (case-insensitive). When provided, only this label is searched — built-in label lists and customLabels are skipped. Use for non-English UIs or dialog buttons with unusual labels.',
      },
      serial: {
        type: 'string',
        description: 'Optional device serial when multiple devices are connected',
      },
    },
    required: [],
  };

  /**
   * MCP entry point — delegates to {@link executeDismissDialog}.
   * @param args - Raw arguments from the MCP client (validated against inputSchema).
   * @returns Tool result object with `success` boolean and data/error.
   */
  async execute(args: Record<string, unknown>): Promise<object> {
    return this.executeDismissDialog(args as unknown as DismissDialogArgs);
  }

  /**
   * Performs the dialog dismissal operation on the device.
   * Dumps the UI tree, flattens it, and searches for clickable (or enabled non-clickable)
   * nodes whose text or content-description matches the candidate button labels.
   * Candidates are built from custom labels, built-in accept/reject lists, or a single
   * explicit `buttonLabel`. The first matching button found is tapped.
   * @param args - Typed dismiss-dialog arguments.
   * @returns Dismiss result with matched label and element info, or error with available texts.
   */
  async executeDismissDialog(args: DismissDialogArgs): Promise<object> {
    const bridge = getUiAutomatorBridge();
    const adb = getAdbClient(args.serial);

    const action = args.action || 'accept';
    const builtInLabels = action === 'accept' ? DIALOG_ACCEPT_LABELS : DIALOG_REJECT_LABELS;
    const candidates = args.buttonLabel
      ? [args.buttonLabel]
      : [...(args.customLabels || []), ...builtInLabels];

    try {
      bridge.clearCache();
      const tree = await bridge.getUiTree();
      const flat = flattenUiTree(tree.nodes);

      const clickableNodes = flat.filter((n) => n.clickable);
      // Fallback pool: enabled nodes that aren't explicitly clickable (some custom views)
      const enabledNonClickable = flat.filter((n) => n.enabled && !n.clickable);

      function labelMatches(n: (typeof flat)[number], lower: string): boolean {
        const textLower = (n.text || '').toLowerCase().trim();
        const descLower = (n.contentDesc || '').toLowerCase().trim();
        return textLower === lower || descLower === lower;
      }

      for (const label of candidates) {
        const lower = label.toLowerCase();

        // First pass: clickable nodes (preferred)
        let match = clickableNodes.find((n) => labelMatches(n, lower));

        // Second pass: enabled non-clickable nodes (some custom dialog views)
        if (!match) {
          match = enabledNonClickable.find((n) => labelMatches(n, lower));
        }

        if (match) {
          const { x, y } = match.center;
          // biome-ignore lint/performance/noAwaitInLoops: sequential label matching returns first hit
          const result = await adb.tap(x, y);

          return {
            success: result.success,
            message: result.success
              ? `Clicked "${match.text || match.contentDesc}" (action: ${action})`
              : result.error,
            matchedLabel: match.text || match.contentDesc,
            element: {
              text: match.text,
              contentDesc: match.contentDesc,
              className: match.className,
              resourceId: match.resourceId,
              bounds: match.bounds,
              center: match.center,
            },
            action,
          };
        }
      }

      // Nothing found — report available clickable texts
      const availableTexts = [...clickableNodes, ...enabledNonClickable]
        .map((n) => n.text || n.contentDesc)
        .filter(Boolean);
      return {
        success: false,
        error: `No ${action} dialog button found. Searched for: ${candidates.slice(0, 8).join(', ')}${candidates.length > 8 ? '...' : ''}.`,
        errorCode: 'NO_DIALOG_BUTTON',
        availableClickableTexts: availableTexts.slice(0, 20),
        hint: `Use customLabels:["Cancel","OK"] (or whatever labels the dialog shows) to override the search. Alternatively use ui_clickByText with the exact label visible on screen. Available texts on screen: ${availableTexts.slice(0, 10).join(', ') || '(none found)'}.`,
      };
    } catch (error) {
      return {
        success: false,
        // biome-ignore lint/nursery/noBaseToString: String() on unknown error is intentional
        error: error instanceof Error ? error.message : String(error),
        errorCode: 'DISMISS_ERROR',
      };
    }
  }
}
