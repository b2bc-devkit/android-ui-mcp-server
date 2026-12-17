/**
 * `StreamQualityWidget` — the floating stream-quality control in the
 * bottom-left corner of the Live Preview stage. A gear button opens a
 * popover with encoder settings (resolution cap, FPS cap, bit rate) and
 * session toggles (stay awake, show touches, clipboard sync). Every change
 * is applied live (debounced) — the backend restarts the scrcpy session
 * transparently, the video stream re-subscribes and keeps playing.
 *
 * Discovery: the very first preview shows a one-time tooltip pointing at
 * the gear — it mentions the streaming settings and links straight into
 * them. The flag is persisted, so the hint never appears again.
 */
import { Popover, Select, Switch, Tooltip, Typography } from 'antd';
import type React from 'react';
import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import type { LivePreviewStreamOptions } from '../nativeClient.js';
import { Codicon } from './ui/index.js';

/** Quality presets — single click fills all encoder fields at once. */
const PRESETS: Record<string, Pick<LivePreviewStreamOptions, 'maxSize' | 'maxFps' | 'videoBitRate'>> = {
  low: { maxSize: 480, maxFps: 15, videoBitRate: 1_000_000 },
  balanced: { maxSize: 768, maxFps: 30, videoBitRate: 4_000_000 },
  high: { maxSize: 1080, maxFps: 60, videoBitRate: 8_000_000 },
  original: { maxSize: 0, maxFps: 60, videoBitRate: 16_000_000 },
};

const RESOLUTION_CHOICES = [360, 480, 576, 768, 1024, 1080, 1440, 0] as const;
// 120 fps is deliberately absent: emulator encoders can't sustain it — the
// stream decoder ended up permanently lagging and rendering artifacts.
const FPS_CHOICES = [10, 15, 24, 30, 60] as const;
const BIT_RATE_CHOICES = [500_000, 1_000_000, 2_000_000, 4_000_000, 8_000_000, 16_000_000] as const;

/// How long a control edit waits before being applied — coalesces bursts of
/// changes (preset pick, then a tweak) into a single stream restart.
const APPLY_DEBOUNCE_MS = 400;

const PANEL_SELECT_STYLE: React.CSSProperties = { flex: 1, minWidth: 0 };

/// 8px popover↔button gap — same as the widget's 8px stage inset, so all
/// spacings around the panel are equal (AntD's default is tighter).
const POPOVER_ALIGN = { offset: [0, -8] as [number, number] };

/// One-time discovery hint: shown on the first-ever preview, persisted so
/// it never comes back, auto-hidden if the user ignores it.
const HINT_STORAGE_KEY = 'livePreviewStreamSettingsHintShown.v1';
const HINT_TIMEOUT_MS = 12_000;

/** Human-friendly bit rate label (500000 → "0.5 Mbps"). */
function formatBitRate(bps: number): string {
  const mbps = bps / 1_000_000;
  return `${Number.isInteger(mbps) ? mbps : mbps.toFixed(1)} Mbps`;
}

/** Field-wise options equality — the backend echoes a fresh object on every
 * apply, so identity comparison alone cannot tell "user diverged" from
 * "same values, new object". */
function optionsEqual(
  a: LivePreviewStreamOptions | null,
  b: LivePreviewStreamOptions | null,
): boolean {
  return (
    a === b ||
    (a != null &&
      b != null &&
      a.maxSize === b.maxSize &&
      a.maxFps === b.maxFps &&
      a.videoBitRate === b.videoBitRate &&
      a.stayAwake === b.stayAwake &&
      a.showTouches === b.showTouches &&
      a.clipboardAutosync === b.clipboardAutosync &&
      a.shareHostInternet === b.shareHostInternet)
  );
}

/** Which preset (if any) matches the given encoder fields exactly. */
function presetKeyFor(opts: LivePreviewStreamOptions): string {
  for (const [key, preset] of Object.entries(PRESETS)) {
    if (
      preset.maxSize === opts.maxSize &&
      preset.maxFps === opts.maxFps &&
      preset.videoBitRate === opts.videoBitRate
    ) {
      return key;
    }
  }
  return 'custom';
}

/** Props for the {@link StreamQualityWidget} component. */
export interface StreamQualityWidgetProps {
  /** Translation function for the active locale. */
  t: (key: string) => string;
  /** Effective options for the bound device — `null` while loading. */
  options: LivePreviewStreamOptions | null;
  /** True while an apply is in flight (stream restarting). */
  applying: boolean;
  /** Sends the given options to the backend (each apply restarts the stream). */
  onApply: (options: LivePreviewStreamOptions) => void;
}

/**
 * Renders the floating gear button + quality settings popover.
 *
 * @param props - The {@link StreamQualityWidgetProps} for the component.
 * @returns The stream-quality widget element.
 */
export function StreamQualityWidget({
  t,
  options,
  applying,
  onApply,
}: StreamQualityWidgetProps): React.ReactElement {
  const [open, setOpen] = useState(false);
  const [hintVisible, setHintVisible] = useState(false);
  /// One-time discovery hint instead of the old auto-opened popover: on the
  /// first effective options of the first-ever preview, point at the gear
  /// with a tooltip that links into the settings. The persisted flag is
  /// written the moment the hint shows — it is never displayed again.
  const hintArmedRef = useRef(false);
  useEffect(() => {
    if (hintArmedRef.current || options == null) return;
    hintArmedRef.current = true;
    try {
      if (window.localStorage.getItem(HINT_STORAGE_KEY) != null) return;
      window.localStorage.setItem(HINT_STORAGE_KEY, '1');
    } catch {
      // Storage unavailable — the hint still shows once for this mount.
    }
    setHintVisible(true);
  }, [options]);

  /// The hint dismisses itself when ignored — it must not float over the
  /// stage forever.
  useEffect(() => {
    if (!hintVisible) return undefined;
    const timer = window.setTimeout(() => setHintVisible(false), HINT_TIMEOUT_MS);
    return () => window.clearTimeout(timer);
  }, [hintVisible]);

  const onPopoverOpenChange = useCallback((next: boolean) => {
    setOpen(next);
    if (next) setHintVisible(false);
  }, []);

  /// The hint's inline link is a shortcut straight into the settings.
  const onHintOpenSettings = useCallback(() => {
    setHintVisible(false);
    setOpen(true);
  }, []);

  /// The values shown in the controls — the last backend echo, or the user's
  /// edits when they have diverged from it.
  const [draft, setDraft] = useState<LivePreviewStreamOptions | null>(null);

  // Keep the draft in sync with the effective backend values (the merged /
  // clamped echo that arrives after every apply), UNLESS the user has already
  // diverged from the last echo — an in-flight apply must not clobber edits
  // made while it was in flight. The "adjust state during render" idiom.
  const [prevOptions, setPrevOptions] = useState(options);
  if (options !== prevOptions) {
    setPrevOptions(options);
    setDraft((prev) => (optionsEqual(prev, prevOptions) ? options : prev));
  }

  // Live-apply: every control edit produces a new draft object, which this
  // effect debounces into one backend apply. A draft equal to the echoed
  // options only mirrors backend state — nothing to send (the value check
  // also stops the apply → echo → re-apply loop an identity check would
  // cause). The cleanup clears the pending timer, so a burst of edits
  // yields exactly one apply.
  useEffect(() => {
    if (draft == null || optionsEqual(draft, options)) return;
    const timer = setTimeout(() => onApply(draft), APPLY_DEBOUNCE_MS);
    return () => clearTimeout(timer);
  }, [draft, options, onApply]);

  const patch = useCallback((part: Partial<LivePreviewStreamOptions>) => {
    setDraft((prev) => (prev ? { ...prev, ...part } : prev));
  }, []);

  const onMaxSizeChange = useCallback((maxSize: number) => patch({ maxSize }), [patch]);
  const onMaxFpsChange = useCallback((maxFps: number) => patch({ maxFps }), [patch]);
  const onBitRateChange = useCallback(
    (videoBitRate: number) => patch({ videoBitRate }),
    [patch],
  );
  const onStayAwakeChange = useCallback((stayAwake: boolean) => patch({ stayAwake }), [patch]);
  const onShowTouchesChange = useCallback(
    (showTouches: boolean) => patch({ showTouches }),
    [patch],
  );
  const onClipboardSyncChange = useCallback(
    (clipboardAutosync: boolean) => patch({ clipboardAutosync }),
    [patch],
  );
  const onShareHostInternetChange = useCallback(
    (shareHostInternet: boolean) => patch({ shareHostInternet }),
    [patch],
  );

  const onPresetChange = useCallback(
    (key: string) => {
      const preset = PRESETS[key];
      if (preset) patch(preset);
    },
    [patch],
  );

  const presetOptions = useMemo(
    () => [
      { value: 'low', label: t('livePreviewPresetLow') },
      { value: 'balanced', label: t('livePreviewPresetBalanced') },
      { value: 'high', label: t('livePreviewPresetHigh') },
      { value: 'original', label: t('livePreviewPresetOriginal') },
      { value: 'custom', label: t('livePreviewPresetCustom'), disabled: true },
    ],
    [t],
  );

  const resolutionOptions = useMemo(
    () =>
      RESOLUTION_CHOICES.map((size) => ({
        value: size,
        label: size === 0 ? t('livePreviewResolutionOriginal') : `${size}px`,
      })),
    [t],
  );

  const fpsOptions = useMemo(
    () => FPS_CHOICES.map((fps) => ({ value: fps, label: `${fps}` })),
    [],
  );

  const bitRateOptions = useMemo(
    () => BIT_RATE_CHOICES.map((bps) => ({ value: bps, label: formatBitRate(bps) })),
    [],
  );

  const disabled = options == null || draft == null;

  const panel = (
    <div className="live-preview-stream-panel">
      <div className="live-preview-stream-row">
        <span className="live-preview-stream-label">{t('livePreviewQualityPreset')}</span>
        <Select
          size="small"
          style={PANEL_SELECT_STYLE}
          value={draft ? presetKeyFor(draft) : 'balanced'}
          options={presetOptions}
          onChange={onPresetChange}
          disabled={disabled}
          suffixIcon={<Codicon name="chevron-down" />}
        />
      </div>
      <div className="live-preview-stream-row">
        <span className="live-preview-stream-label">{t('livePreviewMaxResolution')}</span>
        <Select
          size="small"
          style={PANEL_SELECT_STYLE}
          value={draft?.maxSize}
          options={resolutionOptions}
          onChange={onMaxSizeChange}
          disabled={disabled}
          suffixIcon={<Codicon name="chevron-down" />}
        />
      </div>
      <div className="live-preview-stream-row">
        <span className="live-preview-stream-label">{t('livePreviewMaxFps')}</span>
        <Select
          size="small"
          style={PANEL_SELECT_STYLE}
          value={draft?.maxFps}
          options={fpsOptions}
          onChange={onMaxFpsChange}
          disabled={disabled}
          suffixIcon={<Codicon name="chevron-down" />}
        />
      </div>
      <div className="live-preview-stream-row">
        <span className="live-preview-stream-label">{t('livePreviewBitRate')}</span>
        <Select
          size="small"
          style={PANEL_SELECT_STYLE}
          value={draft?.videoBitRate}
          options={bitRateOptions}
          onChange={onBitRateChange}
          disabled={disabled}
          suffixIcon={<Codicon name="chevron-down" />}
        />
      </div>
      <div className="live-preview-stream-row">
        <span className="live-preview-stream-label">{t('livePreviewStayAwake')}</span>
        <Switch
          size="small"
          checked={draft?.stayAwake ?? false}
          onChange={onStayAwakeChange}
          disabled={disabled}
        />
      </div>
      <div className="live-preview-stream-row">
        <span className="live-preview-stream-label">{t('livePreviewShowTouches')}</span>
        <Switch
          size="small"
          checked={draft?.showTouches ?? false}
          onChange={onShowTouchesChange}
          disabled={disabled}
        />
      </div>
      <div className="live-preview-stream-row">
        <span className="live-preview-stream-label">{t('livePreviewClipboardSync')}</span>
        <Switch
          size="small"
          checked={draft?.clipboardAutosync ?? false}
          onChange={onClipboardSyncChange}
          disabled={disabled}
        />
      </div>
      <div className="live-preview-stream-row">
        <span className="live-preview-stream-label">{t('livePreviewShareHostInternet')}</span>
        <Switch
          size="small"
          checked={draft?.shareHostInternet ?? true}
          onChange={onShareHostInternetChange}
          disabled={disabled}
        />
      </div>
      <Typography.Text type="secondary" className="live-preview-stream-hint">
        {t('livePreviewOptionsRestartHint')}
      </Typography.Text>
    </div>
  );

  /// One-time discovery tooltip: the message plus an inline link straight
  /// into the settings popover. Fully controlled — hover never reopens it.
  const hintContent = (
    <span className="live-preview-stream-hint">
      {t('livePreviewStreamSettingsHint')}{' '}
      <Typography.Link className="live-preview-stream-hint-link" onClick={onHintOpenSettings}>
        {t('livePreviewStreamSettingsHintLink')}
      </Typography.Link>
    </span>
  );

  return (
    <Tooltip open={hintVisible} title={hintContent} placement="topLeft">
      <span className="live-preview-stream-widget-anchor">
        <Popover
          open={open}
          onOpenChange={onPopoverOpenChange}
          trigger="click"
          placement="topLeft"
          align={POPOVER_ALIGN}
          arrow={false}
          content={panel}
        >
          <button
            type="button"
            className="live-preview-stream-widget-btn"
            title={hintVisible ? undefined : t('livePreviewStreamSettings')}
            aria-label={t('livePreviewStreamSettings')}
            disabled={options == null}
          >
            {applying ? <Codicon name="loading" spin /> : <Codicon name="settings-gear" />}
          </button>
        </Popover>
      </span>
    </Tooltip>
  );
}
