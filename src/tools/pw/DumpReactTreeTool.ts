/**
 * MCP Tool: pw_dump_react_tree (alias)
 * Alias for React tree dump with optional rootSelector/maxDepth/includeProps.
 */

import type { McpTool } from '../McpTool.js';
import { GetReactTreeTool, type PwGetReactTreeArgs } from './GetReactTreeTool.js';

/**
 * Renders a React tree structure into a human-readable indented text format,
 * optionally including selected props for each node.
 * @param roots - Array of root node objects from the React tree response.
 * @param includeProps - Optional list of prop names to include in the output.
 * @returns A newline-separated string representation of the tree.
 */
function renderReactTreeText(roots: unknown, includeProps?: string[]): string {
  const lines: string[] = [];
  const wanted = Array.isArray(includeProps) ? includeProps : [];

  const visit = (node: Record<string, unknown>, depth: number): void => {
    const name = String(node.componentName || node.name || node.type || 'Unknown');
    const id = node.id ? `#${String(node.id)}` : '';
    let propsPart = '';
    if (wanted.length > 0 && node.props && typeof node.props === 'object') {
      const props = node.props as Record<string, unknown>;
      const picked = wanted
        .filter((k) => typeof props[k] !== 'undefined')
        .map((k) => `${k}=${JSON.stringify(props[k])}`);
      if (picked.length > 0) propsPart = ` { ${picked.join(', ')} }`;
    }
    lines.push(`${'  '.repeat(depth)}- ${name}${id}${propsPart}`);

    const children = Array.isArray(node.children) ? node.children : [];
    for (const child of children) {
      if (child && typeof child === 'object') {
        visit(child as Record<string, unknown>, depth + 1);
      }
    }
  };

  if (Array.isArray(roots)) {
    for (const root of roots) {
      if (root && typeof root === 'object') {
        visit(root as Record<string, unknown>, 0);
      }
    }
  }

  return lines.join('\n');
}

export interface PwDumpReactTreeArgs {
  /** Optional root selector (informational; traversal starts from detected React roots). */
  rootSelector?: string;
  /** Maximum depth to traverse (default: 10). */
  maxDepth?: number;
  /** Optional list of prop names to include in the textual output. */
  includeProps?: string[];
  /** CDP RPC timeout in milliseconds (default: 30000). */
  timeoutMs?: number;
  /** Optional package name to explicitly target a specific WebView. */
  packageName?: string;
}

/**
 * Implements the `pw_dump_react_tree` MCP tool.
 * Dumps the React component tree as a readable text summary, delegating to `pw_getReactTree` and rendering the result with optional props.
 */
export class DumpReactTreeTool implements McpTool {
  readonly name = 'pw_dump_react_tree';
  readonly description =
    'Alias for React tree dump with optional rootSelector/maxDepth/includeProps. Returns a readable tree summary.';
  readonly inputSchema = {
    type: 'object' as const,
    properties: {
      rootSelector: {
        type: 'string',
        description:
          'Optional root selector (currently informational; traversal starts from detected React roots).',
      },
      maxDepth: { type: 'number', description: 'Maximum depth to traverse (default: 10).' },
      includeProps: {
        type: 'array',
        items: { type: 'string' },
        description: 'Optional list of props names to include in textual output.',
      },
      timeoutMs: {
        type: 'number',
        description: 'CDP RPC timeout in milliseconds (default: 30000).',
      },
      packageName: {
        type: 'string',
        description: 'Optional package name for explicit WebView selection.',
      },
    },
    required: [] as string[],
  };

  /**
   * MCP entry point — delegates to the internal execution method.
   * @param args - Raw arguments from the MCP client (validated against inputSchema).
   * @returns Tool result object with `success` boolean and data/error.
   */
  async execute(args: Record<string, unknown>): Promise<object> {
    return this.executePwDumpReactTree(args as unknown as PwDumpReactTreeArgs);
  }

  /**
   * Delegates to `GetReactTreeTool` to fetch the tree, then renders it into a
   * readable text format using `renderReactTreeText`.
   * @param args - Validated arguments (rootSelector, maxDepth, includeProps, timeout, packageName).
   * @returns The base result augmented with a `tree` text field and rendering metadata.
   */
  async executePwDumpReactTree(args: PwDumpReactTreeArgs): Promise<object> {
    const getReactTreeTool = new GetReactTreeTool();
    const base = await getReactTreeTool.executePwGetReactTree({
      maxDepth: args.maxDepth,
      timeoutMs: args.timeoutMs,
      packageName: args.packageName,
    } as PwGetReactTreeArgs);

    const rec = base as Record<string, unknown>;
    const result = rec.result as Record<string, unknown> | undefined;
    const roots = result?.roots;
    const tree = renderReactTreeText(roots, args.includeProps);

    return {
      ...rec,
      result: {
        ...(result || {}),
        tree,
        rootSelector: args.rootSelector || '#root',
        includeProps: args.includeProps || [],
      },
    };
  }
}
