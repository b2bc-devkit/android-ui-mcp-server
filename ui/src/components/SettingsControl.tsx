/**
 * `SettingsControl` — the gear affordance in the unified header opening a
 * small settings popover: language and theme pickers. Both used to live as
 * raw selects directly in the header bar; they are rare-change preferences,
 * so they move into this quiet control instead.
 */
import { Popover, Select, Typography } from 'antd';
import type React from 'react';
import { memo, useCallback, useMemo, useState } from 'react';
import { LOCALE_OPTIONS, type Locale } from '../i18n/index.js';
import type { ThemeMode } from '../types.js';
import { Codicon, FlagIcon } from './ui/index.js';

/** Props for the {@link SettingsControl} component. */
export interface SettingsControlProps {
  /** Translation function for the active locale. */
  t: (key: string) => string;
  /** Currently active locale code. */
  activeLocale: string;
  /** Locale change handler. */
  onLocaleChange: (locale: Locale) => void;
  /** Currently active theme mode. */
  themeMode: ThemeMode;
  /** Theme change handler. */
  onThemeChange: (mode: ThemeMode) => void;
}

/**
 * Renders the header settings gear + popover.
 *
 * @param props - The {@link SettingsControlProps} for the component.
 * @returns The settings control element.
 */
export const SettingsControl = memo(({
  t,
  activeLocale,
  onLocaleChange,
  themeMode,
  onThemeChange,
}: SettingsControlProps): React.ReactElement => {
  const [open, setOpen] = useState(false);

  const handleLocale = useCallback(
    (value: string) => {
      onLocaleChange(value as Locale);
    },
    [onLocaleChange],
  );

  const handleTheme = useCallback(
    (value: string) => {
      onThemeChange(value as ThemeMode);
    },
    [onThemeChange],
  );

  const localeSelectOptions = useMemo(
    () =>
      LOCALE_OPTIONS.map((opt) => ({
        value: opt.value as string,
        label: (
          <span className="settings-locale-option">
            <FlagIcon country={opt.country} />
            <span>{opt.label}</span>
          </span>
        ),
      })),
    [],
  );

  const themeSelectOptions = useMemo(
    () => [
      { value: 'dark', label: t('dark') },
      { value: 'light', label: t('light') },
    ],
    [t],
  );

  return (
    <Popover
      trigger="click"
      placement="bottomRight"
      open={open}
      onOpenChange={setOpen}
      title={t('settingsTitle')}
      content={
        <div className="settings-popover">
          <div className="settings-popover-row">
            <Typography.Text type="secondary">{t('settingsLanguage')}</Typography.Text>
            <Select
              size="small"
              value={activeLocale}
              onChange={handleLocale}
              className="settings-popover-select"
              data-testid="settings-language-select"
              options={localeSelectOptions}
              suffixIcon={<Codicon name="chevron-down" />}
            />
          </div>
          <div className="settings-popover-row">
            <Typography.Text type="secondary">{t('settingsTheme')}</Typography.Text>
            <Select
              size="small"
              value={themeMode}
              onChange={handleTheme}
              className="settings-popover-select"
              data-testid="settings-theme-select"
              options={themeSelectOptions}
              suffixIcon={<Codicon name="chevron-down" />}
            />
          </div>
        </div>
      }
    >
      <button
        type="button"
        className="header-icon-btn"
        data-testid="settings-control"
        aria-label={t('settingsTitle')}
      >
        <Codicon name="settings-gear" />
      </button>
    </Popover>
  );
});
