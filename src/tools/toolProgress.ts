/**
 * Tool progress reporting — decoupled from registry to avoid circular imports.
 */

export interface ToolProgressEvent {
  invocationId: number;
  toolName: string;
  /** Human-readable stage label, e.g. 'stopping', 'transferring', 'installing', 'launching' */
  stage: string;
  transferredBytes: number;
  totalBytes: number;
  /** Unix ms timestamp when the tool invocation started (from invocationContext) */
  startedAt: number;
}

let progressReporter: ((event: ToolProgressEvent) => void) | null = null;

export function setToolProgressReporter(
  reporter: ((event: ToolProgressEvent) => void) | null
): void {
  progressReporter = reporter;
}

export function reportToolProgress(event: ToolProgressEvent): void {
  progressReporter?.(event);
}
