/**
 * Common interface for all MCP tool implementations.
 *
 * Each tool is implemented as a class that implements this interface,
 * following Java-like conventions (one class per file, file name = class name).
 */

export interface McpTool {
  /** Tool name as exposed to MCP clients (e.g. `adb_devices`). */
  name: string;
  /** Human-readable description shown in the MCP tool list. */
  description: string;
  /** JSON Schema describing accepted arguments. */
  inputSchema: {
    type: 'object';
    properties: Record<string, unknown>;
    required: string[];
  };
  /**
   * Executes the tool with the given arguments.
   * @param args - Key-value arguments matching {@link inputSchema}.
   * @returns A result object (typically `{ success, output?, error? }`).
   */
  execute(args: Record<string, unknown>): Promise<object>;
}
