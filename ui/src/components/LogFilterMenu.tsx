/**
 * `LogFilterMenu` — the "Log filter (n/5)" dropdown in the Diagnostics
 * console toolbar. Each log level (trace/debug/info/warn/error) is a
 * checkbox item so levels can be toggled independently.
 */

import { DownOutlined } from '@ant-design/icons';
import type { CheckboxChangeEvent, MenuProps } from 'antd';
import { Checkbox, Dropdown } from 'antd';
import type React from 'react';
import { useCallback, useMemo } from 'react';
import { AppButton } from './ui/index.js';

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
  trace: false,
  debug: false,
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
}

/**
 * Renders the log-level filter dropdown.
 *
 * @param props - The {@link LogFilterMenuProps} for the component.
 * @returns The dropdown element.
 */
/** Single level checkbox item inside the filter dropdown. */
function LogLevelCheckbox({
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
  const onChange = useCallback(
    (e: CheckboxChangeEvent) => onToggle(level, e.target.checked),
    [level, onToggle],
  );
  return (
    <Checkbox
      checked={checked}
      onChange={onChange}
      className={`log-filter-checkbox log-filter-checkbox-${level}`}
    >
      <span className={`log-level-badge log-level-badge-${level}`}>
        {level.charAt(0).toUpperCase()}
      </span>
      {label}
    </Checkbox>
  );
}

export function LogFilterMenu({
  t,
  filter,
  onToggle,
}: LogFilterMenuProps): React.ReactElement {
  const filterMenuItems: MenuProps['items'] = useMemo(
    () =>
      LEVEL_KEYS.map((level) => ({
        key: level,
        label: (
          <LogLevelCheckbox
            level={level}
            checked={filter[level]}
            label={t(LEVEL_I18N_KEYS[level])}
            onToggle={onToggle}
          />
        ),
      })),
    [filter, t, onToggle],
  );

  const menu = useMemo(() => ({ items: filterMenuItems }), [filterMenuItems]);

  const activeCount = LEVEL_KEYS.filter((k) => filter[k]).length;

  return (
    <Dropdown menu={menu} trigger={CLICK_TRIGGER} placement="bottomLeft">
      <AppButton size="small" icon={<DownOutlined />} iconPosition="end">
        {t('logFilter')} ({activeCount}/5)
      </AppButton>
    </Dropdown>
  );
}
