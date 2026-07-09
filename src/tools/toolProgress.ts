/**
 * Tool progress reporting — decoupled from registry to avoid circular imports.
 */

/**
 * Event emitted by long-running tools (e.g. file transfers) to report progress.
 */
export interface ToolProgressEvent {
  /** Invocation id from {@link ToolInvocationContext}. */
  invocationId: number;
  /** Tool name (e.g. `adb_install`). */
  toolName: string;
  /** Human-readable stage label, e.g. 'stopping', 'transferring', 'installing', 'launching' */
  stage: string;
  /** Bytes transferred so far (0 when not applicable). */
  transferredBytes: number;
  /** Total bytes to transfer (0 when unknown or not applicable). */
  totalBytes: number;
  /** Unix ms timestamp when the tool invocation started (from invocationContext) */
  startedAt: number;
}

let progressReporter: ((event: ToolProgressEvent) => void) | null = null;

/**
 * Installs (or clears) the global progress reporter callback.
 * @param reporter - Function invoked on each progress event, or `null` to clear.
 */
export function setToolProgressReporter(
  reporter: ((event: ToolProgressEvent) => void) | null,
): void {
  progressReporter = reporter;
}

/**
 * Emits a tool progress event to the currently installed reporter (if any).
 * @param event - The progress event to report.
 */
export function reportToolProgress(event: ToolProgressEvent): void {
  progressReporter?.(event);
}
