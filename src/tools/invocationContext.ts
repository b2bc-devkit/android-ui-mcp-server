import { AsyncLocalStorage } from 'node:async_hooks';

/**
 * Context carried through the async call chain for a single tool invocation.
 * Stored in `AsyncLocalStorage` so any deeply-nested helper can access the
 * current invocation identity (for logging, progress reporting, etc.).
 */
export interface ToolInvocationContext {
  /** Monotonically increasing invocation id. */
  id: number;
  /** Tool name (e.g. `adb_devices`). */
  name: string;
  /** Unix ms timestamp when the invocation started. */
  startedAt: number;
  /** Optional agent identifier supplied by the MCP client. */
  agentId?: string;
  /** Optional human-readable agent label. */
  agentLabel?: string;
}

const invocationStorage = new AsyncLocalStorage<ToolInvocationContext>();

/**
 * Runs `callback` with `context` set as the current tool invocation context.
 * The context is available to any async descendant via {@link getToolInvocationContext}.
 * @param context - The invocation context to propagate.
 * @param callback - The async function to execute within the context scope.
 * @returns The value returned by `callback`.
 */
export function runWithToolInvocationContext<T>(
  context: ToolInvocationContext,
  callback: () => Promise<T>,
): Promise<T> {
  return invocationStorage.run(context, callback);
}

/**
 * Returns the tool invocation context for the current async scope, or `undefined`
 * if called outside of a {@link runWithToolInvocationContext} scope.
 */
export function getToolInvocationContext(): ToolInvocationContext | undefined {
  return invocationStorage.getStore();
}
