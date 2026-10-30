/**
 * `LivePreviewStartupOverlay` — centered card shown in the preview stage
 * while a live preview is being established. Styled like the stream
 * settings popover, it lists the backend-reported startup phases
 * (waiting for device → emulator booting → starting stream) with
 * done/current/pending step markers and an optional detail line — so a
 * still-booting emulator shows real progress instead of a bare
 * "Connecting…" label on a black stage.
 */
import type React from 'react';
import type { ScrcpyStartupStatus } from '../types.js';
import { Codicon } from './ui/index.js';

/// Ordered startup steps — index in this array defines step ordering for
/// the done/current/pending markers.
const STEPS = ['waitingForDevice', 'booting', 'starting'] as const;

const STEP_LABEL_KEY: Record<(typeof STEPS)[number], string> = {
  waitingForDevice: 'livePreviewStartupWait',
  booting: 'livePreviewStartupBoot',
  starting: 'livePreviewStartupStream',
};

/** Props for the {@link LivePreviewStartupOverlay} component. */
export interface LivePreviewStartupOverlayProps {
  /** Translation function for the active locale. */
  t: (key: string) => string;
  /** Backend-reported startup status (absent until the first phase lands). */
  startup?: ScrcpyStartupStatus;
  /** True when the preview connection itself failed. */
  failed?: boolean;
  /** Invoke-level error text — fallback detail when `startup` is absent. */
  errorMessage?: string;
}

/**
 * Renders the centered startup-progress card.
 *
 * @param props - The {@link LivePreviewStartupOverlayProps} for the component.
 * @returns The startup overlay element.
 */
export function LivePreviewStartupOverlay({
  t,
  startup,
  failed,
  errorMessage,
}: LivePreviewStartupOverlayProps): React.ReactElement {
  const error = failed === true || startup?.phase === 'error';
  const current = STEPS.indexOf(
    startup?.phase === 'error' ? 'starting' : (startup?.phase ?? 'waitingForDevice'),
  );
  const detail = startup?.detail ?? (error ? errorMessage : undefined);
  return (
    <div className="live-preview-startup">
      <div className="live-preview-startup-card">
        <div className={`live-preview-startup-title${error ? ' is-error' : ''}`}>
          <Codicon name={error ? 'error' : 'loading'} spin={!error} />
          <span>{error ? t('livePreviewStartupFailed') : t('livePreviewStartupTitle')}</span>
        </div>
        <div className="live-preview-startup-steps">
          {STEPS.map((step, index) => {
            const state = index < current ? 'done' : index === current ? 'current' : 'pending';
            return (
              <div key={step} className={`live-preview-startup-step is-${state}`}>
                <Codicon
                  name={
                    state === 'done'
                      ? 'check'
                      : state === 'current'
                        ? 'loading'
                        : 'circle-outline'
                  }
                  spin={state === 'current'}
                />
                <span>{t(STEP_LABEL_KEY[step])}</span>
              </div>
            );
          })}
        </div>
        {detail ? <div className="live-preview-startup-detail">{detail}</div> : null}
      </div>
    </div>
  );
}
