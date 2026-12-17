/**
 * `LogFilterMenu` — the Diagnostics console toolbar filter controls:
 * - Levels dropdown — trace/debug/info/warn/error toggles.
 * - Components dropdown — one entry per `[TAG]` component seen in the log
 *   (`scrcpy`, `uia2`, `net`/`Network traffic`, `daemon`, …). All entries
 *   are enabled by default; a component disappears only when unchecked.
 */
import type { MenuProps } from 'antd';
import { Dropdown } from 'antd';
import type React from 'react';
import { useCallback, useMemo } from 'react';
import { componentIconName, LOG_COMPONENT_OTHER } from '../utils/logHelpers.js';
import { Codicon, AppButton } from './ui/index.js';

const CLICK_TRIGGER: Array<'click' | 'hover' | 'contextMenu'> = ['click'];

/** Log level filter state — each level can be toggled independently. */
export interface LogLevelFilterState {
  trace: boolean;
  debug: boolean;
  info: boolean;
  warn: boolean;
  error: boolean;
}

/** All log levels visible by default. */
export const DEFAULT_LOG_FILTER: LogLevelFilterState = {
  trace: true,
  debug: true,
  info: true,
  warn: true,
  error: true,
};

const LEVEL_KEYS: readonly (keyof LogLevelFilterState)[] = [
  'trace',
  'debug',
  'info',
  'warn',
  'error',
];

const LEVEL_I18N_KEYS: Record<keyof LogLevelFilterState, string> = {
  trace: 'logFilterTrace',
  debug: 'logFilterDebug',
  info: 'logFilterInfo',
  warn: 'logFilterWarn',
  error: 'logFilterError',
};

/** Level → Lucide glyph: footsteps for trace, the classic bug for debug,
 * then the universal info / warning-triangle / x-circle severity shapes. */
const LEVEL_ICON_NAMES: Record<keyof LogLevelFilterState, string> = {
  trace: 'footprints',
  debug: 'bug',
  info: 'info',
  warn: 'warning',
  error: 'circle-x',
};

/** Component tags → i18n keys for their display labels. Covers the
 * backend log prefixes (`[ADB]`, `[NET]`, `[SCRCPY]`, `[UIA2]`, module-path
 * tags like `emulator_cache::…` already folded to their first segment) and
 * the frontend console tags (component/hook names, lowercased). */
const COMPONENT_I18N_KEYS: Record<string, string> = {
  adb: 'logFilterCompAdb',
  app: 'logFilterCompApp',
  daemon: 'logFilterCompDaemon',
  diagnostics: 'logFilterCompDiagnostics',
  emulator: 'logFilterCompEmulator',
  emulator_cache: 'logFilterCompEmulatorCache',
  emulatorrow: 'logFilterCompEmulators',
  emulatorsection: 'logFilterCompEmulators',
  useemulators: 'logFilterCompEmulators',
  useemulatoractions: 'logFilterCompEmulators',
  usecreateemulator: 'logFilterCompEmulators',
  host: 'logFilterCompHost',
  mcp: 'logFilterCompMcp',
  scrcpy: 'logFilterCompScrcpy',
  scrcpy_manager: 'logFilterCompScrcpyManager',
  start_live_preview: 'logFilterCompLivePreview',
  uselivepreview: 'logFilterCompLivePreview',
  livepreviewsection: 'logFilterCompLivePreview',
  uia2: 'logFilterCompUia2',
  'ui-event': 'logFilterCompUiEvents',
  useuievents: 'logFilterCompUiEvents',
  xtermconsole: 'logFilterCompConsole',
  header: 'logFilterCompHeader',
  sessionrow: 'logFilterCompSessions',
  sessionhelpers: 'logFilterCompSessions',
  agentslist: 'logFilterCompAgents',
  toolslist: 'logFilterCompTools',
  toolprogress: 'logFilterCompTools',
  usetools: 'logFilterCompTools',
  errorboundary: 'logFilterCompErrors',
  useerrortoast: 'logFilterCompErrors',
  usesnapshotfeed: 'logFilterCompSnapshotFeed',
  usesetupclients: 'logFilterCompSetup',
};

/**
 * Display label for a component tag: a human-friendly name from
 * {@link COMPONENT_I18N_KEYS} where the tag is known, with two special
 * cases first — `net` ("Network traffic") and `other` (untagged output).
 * Unknown tags get prettified (`foo_bar`/`fooBar` → "Foo bar") instead of
 * showing the raw technical name.
 */
function componentLabel(component: string, t: (key: string) => string): string {
  if (component === 'net') return t('logFilterNetworkTraffic');
  if (component === LOG_COMPONENT_OTHER) return t('logFilterOther');
  const key = COMPONENT_I18N_KEYS[component];
  if (key) return t(key);
  const words = component
    .replace(/_/g, ' ')
    .replace(/([a-z0-9])([A-Z])/g, '$1 $2')
    .replace(/\s+/g, ' ')
    .trim();
  return words.charAt(0).toUpperCase() + words.slice(1);
}

/**
 * Props for the {@link LogFilterMenu} component.
 */
export interface LogFilterMenuProps {
  /** Translation function for the active locale. */
  t: (key: string) => string;
  /** Current per-level filter state. */
  filter: LogLevelFilterState;
  /** Toggle a single level on/off. */
  onToggle: (key: keyof LogLevelFilterState, checked: boolean) => void;
  /** Component tags observed in the log, already sorted. */
  components: string[];
  /** Components currently filtered out — empty set means all visible. */
  disabledComponents: ReadonlySet<string>;
  /** Toggle a single component on/off (`checked` = visible). */
  onToggleComponent: (component: string, checked: boolean) => void;
}

interface FilterOptionProps {
  checked: boolean;
  label: React.ReactNode;
  onToggle: (checked: boolean) => void;
  /** Stable legacy/test hook applied to the native checkbox input. */
  inputClassName?: string;
}

/** Shared custom filter row — the checkmark communicates selection while the
 * menu stays visually aligned with the app's floating-glass dropdowns. */
function FilterOption({
  checked,
  label,
  onToggle,
  inputClassName,
}: FilterOptionProps): React.ReactElement {
  const stopMenuClose = useCallback((e: React.SyntheticEvent) => {
    e.stopPropagation();
  }, []);
  const onChange = useCallback(
    (e: React.ChangeEvent<HTMLInputElement>) => {
      e.stopPropagation();
      onToggle(e.target.checked);
    },
    [onToggle],
  );
  return (
    <label className={`log-filter-option${checked ? ' is-checked' : ''}`}>
      <input
        type="checkbox"
        className={`log-filter-native${inputClassName ? ` ${inputClassName}` : ''}`}
        checked={checked}
        onClick={stopMenuClose}
        onChange={onChange}
      />
      <span className="log-filter-check" aria-hidden="true">
        <Codicon name="check" />
      </span>
      {label}
    </label>
  );
}

/** Single level item inside the filter dropdown. */
function LogLevelOption({
  level,
  checked,
  label,
  onToggle,
}: {
  level: keyof LogLevelFilterState;
  checked: boolean;
  label: string;
  onToggle: (key: keyof LogLevelFilterState, checked: boolean) => void;
}): React.ReactElement {
  const onToggleChecked = useCallback(
    (nextChecked: boolean) => onToggle(level, nextChecked),
    [level, onToggle],
  );
  return (
    <FilterOption
      checked={checked}
      onToggle={onToggleChecked}
      inputClassName={`log-filter-checkbox-${level}`}
      label={
        <>
          <span className={`log-level-icon log-level-icon-${level}`}>
            <Codicon name={LEVEL_ICON_NAMES[level]} />
          </span>
          <span className="log-filter-component-label">{label}</span>
        </>
      }
    />
  );
}

/** Single component item inside the filter dropdown. */
function ComponentOption({
  component,
  checked,
  label,
  onToggle,
}: {
  component: string;
  checked: boolean;
  label: string;
  onToggle: (component: string, checked: boolean) => void;
}): React.ReactElement {
  const onToggleChecked = useCallback(
    (nextChecked: boolean) => onToggle(component, nextChecked),
    [component, onToggle],
  );
  return (
    <FilterOption
      checked={checked}
      onToggle={onToggleChecked}
      label={
        <>
          <Codicon name={componentIconName(component)} className="log-component-icon" />
          <span className="log-filter-component-label">{label}</span>
        </>
      }
    />
  );
}

export function LogFilterMenu({
  t,
  filter,
  onToggle,
  components,
  disabledComponents,
  onToggleComponent,
}: LogFilterMenuProps): React.ReactElement {
  const levelMenu = useMemo<MenuProps>(
    () => ({
      items: LEVEL_KEYS.map((level) => ({
        key: `level-${level}`,
        label: (
          <LogLevelOption
            level={level}
            checked={filter[level]}
            label={t(LEVEL_I18N_KEYS[level])}
            onToggle={onToggle}
          />
        ),
      })),
    }),
    [t, filter, onToggle],
  );

  const componentMenu = useMemo<MenuProps>(
    () => ({
      items: components.map((component) => ({
        key: `component-${component}`,
        label: (
          <ComponentOption
            component={component}
            checked={!disabledComponents.has(component)}
            label={componentLabel(component, t)}
            onToggle={onToggleComponent}
          />
        ),
      })),
    }),
    [t, components, disabledComponents, onToggleComponent],
  );

  const levelActive = LEVEL_KEYS.filter((k) => filter[k]).length;
  const componentActive = components.filter((c) => !disabledComponents.has(c)).length;

  return (
    <div className="log-filter-menu">
      <Dropdown menu={levelMenu} trigger={CLICK_TRIGGER} placement="bottomLeft">
        <AppButton size="small" icon={<Codicon name="chevron-down" />} iconPosition="end">
          {t('logFilterLevels')} ({levelActive}/{LEVEL_KEYS.length})
        </AppButton>
      </Dropdown>
      <Dropdown
        menu={componentMenu}
        trigger={CLICK_TRIGGER}
        placement="bottomLeft"
        disabled={components.length === 0}
      >
        <AppButton size="small" icon={<Codicon name="chevron-down" />} iconPosition="end">
          {t('logFilterComponents')} ({componentActive}/{components.length})
        </AppButton>
      </Dropdown>
    </div>
  );
}
