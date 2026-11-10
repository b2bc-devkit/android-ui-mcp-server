/**
 * Header component for the admin UI — the Devin IDE-style top bar.
 *
 * A fixed strip (`#191A1B`, `1px` bottom divider) that doubles as the
 * Tauri window drag region (`data-tauri-drag-region`). Left: left-pane
 * toggle. Right: compact MCP controls (stop / close to tray), the
 * language selector, the theme selector and the right-pane toggle.
 * The app name/icon are intentionally omitted — the native window title
 * bar already shows them.
 */
import { Select, Space } from 'antd';
import type React from 'react';
import { useCallback, useMemo } from 'react';
import type { LocaleOption } from '../i18n/index.js';
import type { ThemeMode } from '../types.js';
import { Codicon, AppButton, IconButton } from './ui/index.js';

const LOCALE_SELECT_STYLE: React.CSSProperties = { minWidth: 120 };
const THEME_SELECT_STYLE: React.CSSProperties = { minWidth: 88 };

/**
 * Props for the {@link Header} component.
 */
export interface HeaderProps {
  /** Translation function for the active locale. */
  t: (key: string) => string;
  /** Currently active locale code. */
  activeLocale: string;
  /** Sets the active locale. */
  setActiveLocale: (locale: string) => void;
  /** Current theme mode. */
  themeMode: ThemeMode;
  /** Sets the theme mode. */
  setThemeMode: (mode: ThemeMode) => void;
  /** Locale options for the language selector. */
  localeOptions: readonly LocaleOption[];
  /** Whether a server shutdown is in progress. */
  shuttingDown: boolean;
  /** Callback invoked when the user clicks "stop MCP server". */
  onShutdownServer: () => void;
  /** Whether a bundled uninstaller exists (installed builds only). */
  uninstallAvailable?: boolean;
  /** Callback invoked when the user clicks "uninstall". */
  onUninstall: () => void;
  /** Callback invoked when the user clicks "close to tray". */
  onCloseToTray: () => void;
  /** Whether the left tool pane is collapsed. */
  leftPaneCollapsed: boolean;
  /** Toggle the left tool pane. */
  onToggleLeftPane: () => void;
  /** Whether the right tool pane is collapsed. */
  rightPaneCollapsed: boolean;
  /** Toggle the right tool pane. */
  onToggleRightPane: () => void;
  /** Whether any docked section sits outside its default zone. */
  dockRearranged: boolean;
  /** Restore the default dock layout. */
  onResetDockLayout: () => void;
}

/**
 * Renders the application top bar.
 *
 * @param props - The {@link HeaderProps} for the component.
 * @returns The top bar JSX element.
 */
export function Header({
  t,
  activeLocale,
  setActiveLocale,
  themeMode,
  setThemeMode,
  localeOptions,
  shuttingDown,
  onShutdownServer,
  uninstallAvailable,
  onUninstall,
  onCloseToTray,
  leftPaneCollapsed,
  onToggleLeftPane,
  rightPaneCollapsed,
  onToggleRightPane,
  dockRearranged,
  onResetDockLayout,
}: HeaderProps): React.ReactElement {
  const onThemeModeChange = useCallback(
    (value: string) => {
      console.debug('[Header] action: theme mode change', { mode: value });
      setThemeMode(value as ThemeMode);
    },
    [setThemeMode],
  );

  const onShutdownServerClick = useCallback(() => {
    console.debug('[Header] action: shutdown MCP server');
    onShutdownServer();
  }, [onShutdownServer]);

  const onUninstallClick = useCallback(() => {
    console.debug('[Header] action: uninstall');
    onUninstall();
  }, [onUninstall]);

  const onCloseToTrayClick = useCallback(() => {
    console.debug('[Header] action: close to tray');
    onCloseToTray();
  }, [onCloseToTray]);

  const onResetDockLayoutClick = useCallback(() => {
    console.debug('[Header] action: reset dock layout');
    onResetDockLayout();
  }, [onResetDockLayout]);

  const onLocaleChange = useCallback(
    (value: string) => {
      console.debug('[Header] action: locale change', { locale: value });
      setActiveLocale(value);
    },
    [setActiveLocale],
  );

  const localeSelectOptions = useMemo(
    () =>
      [...localeOptions].map((opt) => ({
        value: opt.value,
        label: (
          <Space size={6}>
            <span className="locale-flag">{opt.flag}</span>
            <span>{opt.label}</span>
          </Space>
        ),
        searchText: opt.label,
      })),
    [localeOptions],
  );

  const themeSelectOptions = useMemo(
    () => [
      {
        value: 'dark',
        label: (
          <Space size={6}>
            <Codicon name="circle-large-filled" />
            <span>{t('dark')}</span>
          </Space>
        ),
      },
      {
        value: 'light',
        label: (
          <Space size={6}>
            <Codicon name="circle-large-outline" />
            <span>{t('light')}</span>
          </Space>
        ),
      },
    ],
    [t],
  );

  return (
    <header className="topbar top-meta-card" data-tauri-drag-region>
      <div className="topbar-brand">
        <IconButton
          icon={<Codicon name="layout-sidebar-left" />}
          onClick={onToggleLeftPane}
          title={leftPaneCollapsed ? 'Show tool window' : 'Hide tool window'}
          className={leftPaneCollapsed ? '' : 'is-active'}
          testId="toggle-left-pane"
        />
      </div>

      <div className="topbar-spacer" />

      <Space size={12} className="topbar-controls">
        <AppButton
          className="mcp-shutdown-btn"
          danger
          icon={shuttingDown ? <Codicon name="loading" spin /> : <Codicon name="stop-circle" />}
          loading={shuttingDown}
          onClick={onShutdownServerClick}
        >
          {t('stopMcpServer')}
        </AppButton>
        {dockRearranged ? (
          <AppButton
            className="reset-dock-layout-btn"
            icon={<Codicon name="discard" />}
            onClick={onResetDockLayoutClick}
            testId="reset-dock-layout"
          >
            {t('restoreDefaultLayout')}
          </AppButton>
        ) : null}
        {uninstallAvailable ? (
          <AppButton
            className="mcp-uninstall-btn"
            danger
            icon={<Codicon name="trash" />}
            disabled={shuttingDown}
            onClick={onUninstallClick}
          >
            {t('uninstall')}
          </AppButton>
        ) : null}
        <AppButton
          className="mcp-close-to-tray-btn"
          icon={<Codicon name="dash" />}
          onClick={onCloseToTrayClick}
        >
          {t('closeToTray')}
        </AppButton>

        <span className="top-control top-control-language">
          <Codicon name="globe" className="header-selector-icon" />
          <Select
            size="small"
            value={activeLocale}
            onChange={onLocaleChange}
            options={localeSelectOptions}
            style={LOCALE_SELECT_STYLE}
            showSearch
            optionFilterProp="searchText"
            variant="borderless"
          />
        </span>

        <span className="top-control top-control-theme">
          <Codicon name="symbol-color" className="header-selector-icon" />
          <Select
            size="small"
            value={themeMode}
            onChange={onThemeModeChange}
            options={themeSelectOptions}
            style={THEME_SELECT_STYLE}
            variant="borderless"
          />
        </span>

        <IconButton
          icon={<Codicon name="layout-sidebar-right" />}
          onClick={onToggleRightPane}
          title={rightPaneCollapsed ? 'Show tool window' : 'Hide tool window'}
          className={rightPaneCollapsed ? '' : 'is-active'}
          testId="toggle-right-pane"
        />
      </Space>
    </header>
  );
}
