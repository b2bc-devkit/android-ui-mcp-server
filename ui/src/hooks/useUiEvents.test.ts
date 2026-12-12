import { describe, expect, it } from 'vitest';
import type { UiEvent } from '../nativeClient.js';
import { detectRevisionGap } from './useUiEvents.js';
import { EMPTY_WIZARD_PROGRESS } from '../types.js';

function snapshotEvent(revision: number): UiEvent {
  return {
    type: 'snapshot',
    data: {
      revision,
      snapshot: {
        phase: 'init',
        statusLevel: 'info',
        statusMessage: '',
        elapsedMs: 0,
        timeoutMs: 0,
        logs: [],
        highlightConnectManual: false,
        showConnectStep: false,
        transport: null,
        pairingMethod: null,
        wizardProgress: EMPTY_WIZARD_PROGRESS,
        activeSessions: [],
        activeTools: [],
        aiAgents: [],
        toolProgress: [],
        uiAutomatorEnabled: true,
      },
    },
  };
}

function logEvent(): UiEvent {
  return { type: 'log', data: { line: 'hello' } };
}

function adbRuntimeEvent(revision: number): UiEvent {
  return {
    type: 'adbRuntime',
    data: { revision, runtime: { installed: true } },
  };
}

function wizardProgressEvent(revision: number): UiEvent {
  return {
    type: 'wizardProgress',
    data: {
      revision,
      progress: {
        ...EMPTY_WIZARD_PROGRESS,
        attempt: 1,
        stage: 'pairing',
        method: 'manual',
      },
    },
  };
}

describe('detectRevisionGap', () => {
  it('first event is never a gap (lastRevision = -1)', () => {
    const event = snapshotEvent(0);
    const result = detectRevisionGap(event, -1);
    expect(result.gap).toBe(false);
    expect(result.nextRevision).toBe(0);
  });

  it('first event with high revision is not a gap (initial state)', () => {
    // If the first event we see has revision 42 (e.g. we connected late),
    // it's not a gap — we just start tracking from 42.
    const event = snapshotEvent(42);
    const result = detectRevisionGap(event, -1);
    expect(result.gap).toBe(false);
    expect(result.nextRevision).toBe(42);
  });

  it('consecutive revisions produce no gap', () => {
    let last = -1;
    for (const rev of [0, 1, 2, 3, 4]) {
      const result = detectRevisionGap(snapshotEvent(rev), last);
      expect(result.gap).toBe(false);
      expect(result.nextRevision).toBe(rev);
      last = result.nextRevision;
    }
  });

  it('detects a gap of 1 (missed one event)', () => {
    // lastRevision=2, next event has revision=4 → gap (missed 3)
    const result = detectRevisionGap(snapshotEvent(4), 2);
    expect(result.gap).toBe(true);
    expect(result.nextRevision).toBe(4);
  });

  it('detects a large gap (missed many events)', () => {
    const result = detectRevisionGap(snapshotEvent(100), 5);
    expect(result.gap).toBe(true);
    expect(result.nextRevision).toBe(100);
  });

  it('duplicate revision is not a gap', () => {
    const result = detectRevisionGap(snapshotEvent(5), 5);
    expect(result.gap).toBe(false);
    expect(result.nextRevision).toBe(5);
  });

  it('out-of-order revision is not a gap and does not regress tracking', () => {
    // If we receive revision 3 after already seeing 5, it's not a gap
    // (it's a duplicate or out-of-order) and we keep tracking at 5.
    const result = detectRevisionGap(snapshotEvent(3), 5);
    expect(result.gap).toBe(false);
    expect(result.nextRevision).toBe(5);
  });

  it('events without revision field are ignored', () => {
    const result = detectRevisionGap(logEvent(), 5);
    expect(result.gap).toBe(false);
    expect(result.nextRevision).toBe(5);
  });

  it('works with adbRuntime events (which also carry revision)', () => {
    const result = detectRevisionGap(adbRuntimeEvent(10), 5);
    expect(result.gap).toBe(true);
    expect(result.nextRevision).toBe(10);
  });

  it('tracks wizardProgress revisions in the shared event sequence', () => {
    let last = -1;
    let result = detectRevisionGap(snapshotEvent(0), last);
    expect(result.gap).toBe(false);
    last = result.nextRevision;

    result = detectRevisionGap(wizardProgressEvent(1), last);
    expect(result.gap).toBe(false);
    expect(result.nextRevision).toBe(1);

    result = detectRevisionGap(wizardProgressEvent(4), 1);
    expect(result.gap).toBe(true);
    expect(result.nextRevision).toBe(4);
  });

  it('gap detection works across event types (snapshot → adbRuntime)', () => {
    // The revision counter is shared across all event types that carry it.
    let last = -1;
    let result = detectRevisionGap(snapshotEvent(0), last);
    expect(result.gap).toBe(false);
    last = result.nextRevision;

    result = detectRevisionGap(adbRuntimeEvent(1), last);
    expect(result.gap).toBe(false);
    last = result.nextRevision;

    // Now skip from 1 to 5 — gap regardless of event type.
    result = detectRevisionGap(snapshotEvent(5), last);
    expect(result.gap).toBe(true);
    expect(result.nextRevision).toBe(5);
  });
});
