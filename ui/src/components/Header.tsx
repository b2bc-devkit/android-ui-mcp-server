/**
 * Header component for the admin UI.
 *
 * Renders the top meta card containing the app title/logo, the language and
 * theme selectors, the MCP server controls (shutdown / close to tray), and
 * the pin/unpin toggle for the header.
 */

import {
  BgColorsOutlined,
  GlobalOutlined,
  LoadingOutlined,
  MinusOutlined,
  MoonOutlined,
  PoweroffOutlined,
  PushpinFilled,
  PushpinOutlined,
  SunOutlined,
} from '@ant-design/icons';
import { Card, Col, Divider, Row, Select, Space, Typography } from 'antd';
import type React from 'react';
import { useCallback, useMemo } from 'react';
import type { LocaleOption } from '../i18n/index.js';
import type { PinLabelKey, ThemeMode } from '../types.js';
import { AppButton } from './AppButton.js';

const ROW_GUTTER: [number, number] = [16, 12];
const LOCALE_SELECT_STYLE: React.CSSProperties = { minWidth: 170 };
const THEME_SELECT_STYLE: React.CSSProperties = { minWidth: 120 };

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
  /** Whether the top meta card is pinned. */
  isTopMetaPinned: boolean;
  /** Setter for the top meta pin state. */
  setIsTopMetaPinned: React.Dispatch<React.SetStateAction<boolean>>;
  /** Whether the top meta card is sticky. */
  isTopMetaSticky: boolean;
  /** Locale options for the language selector. */
  localeOptions: readonly LocaleOption[];
  /** Whether a server shutdown is in progress. */
  shuttingDown: boolean;
  /** Callback invoked when the user clicks "stop MCP server". */
  onShutdownServer: () => void;
  /** Callback invoked when the user clicks "close to tray". */
  onCloseToTray: () => void;
  /** App logo image URL. */
  appLogo: string;
}

/**
 * Renders the header section of the admin UI.
 *
 * @param props - The {@link HeaderProps} for the component.
 * @returns The header JSX element.
 */
export function Header({
  t,
  activeLocale,
  setActiveLocale,
  themeMode,
  setThemeMode,
  isTopMetaPinned,
  setIsTopMetaPinned,
  isTopMetaSticky,
  localeOptions,
  shuttingDown,
  onShutdownServer,
  onCloseToTray,
  appLogo,
}: HeaderProps): React.ReactElement {
  const topMetaPinLabel = t((isTopMetaPinned ? 'unpin' : 'pin') as PinLabelKey);

  const onThemeModeChange = useCallback(
    (value: string) => {
      console.debug('[Header] action: theme mode change', { mode: value });
      setThemeMode(value as ThemeMode);
    },
    [setThemeMode],
  );

  const onPinToggle = useCallback(() => {
    console.debug('[Header] action: toggle pin');
    setIsTopMetaPinned((prev) => !prev);
  }, [setIsTopMetaPinned]);

  const onShutdownServerClick = useCallback(() => {
    console.debug('[Header] action: shutdown MCP server');
    onShutdownServer();
  }, [onShutdownServer]);

  const onCloseToTrayClick = useCallback(() => {
    console.debug('[Header] action: close to tray');
    onCloseToTray();
  }, [onCloseToTray]);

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
        value: 'light',
        label: (
          <Space size={6}>
            <SunOutlined />
            <span>{t('light')}</span>
          </Space>
        ),
      },
      {
        value: 'dark',
        label: (
          <Space size={6}>
            <MoonOutlined />
            <span>{t('dark')}</span>
          </Space>
        ),
      },
    ],
    [t],
  );

  return (
    <Card
      className={`section-card top-meta-card ${isTopMetaPinned ? 'is-pinned' : ''} ${isTopMetaSticky ? 'is-sticky' : ''}`.trim()}
      variant="borderless"
    >
      <Row justify="center" align="middle" gutter={ROW_GUTTER}>
        <Col span={24}>
          <div className="header-title-block">
            <Space className="header-title-wrap" align="center" size={10}>
              <img className="header-logo" src={appLogo} alt={t('appLogoAlt')} />
              <Typography.Title level={2} className="title header-title-centered">
                {t('title')}
              </Typography.Title>
            </Space>
          </div>
        </Col>
        <Col span={24}>
          <div className="header-controls-row">
            <Space wrap size={20}>
              <AppButton
                className="mcp-shutdown-btn"
                danger
                type="primary"
                icon={shuttingDown ? <LoadingOutlined /> : <PoweroffOutlined />}
                loading={shuttingDown}
                onClick={onShutdownServerClick}
              >
                {t('stopMcpServer')}
              </AppButton>
              <AppButton
                className="mcp-close-to-tray-btn"
                icon={<MinusOutlined />}
                onClick={onCloseToTrayClick}
              >
                {t('closeToTray')}
              </AppButton>

              <Divider type="vertical" className="header-separator" />

              <Space size={10} className="top-control top-control-language">
                <GlobalOutlined className="header-selector-icon" />
                <Select
                  value={activeLocale}
                  onChange={onLocaleChange}
                  options={localeSelectOptions}
                  style={LOCALE_SELECT_STYLE}
                  showSearch
                  optionFilterProp="searchText"
                />
              </Space>

              <Divider type="vertical" className="header-separator" />

              <Space size={10} className="top-control top-control-theme">
                <BgColorsOutlined className="header-selector-icon" />
                <Select
                  value={themeMode}
                  onChange={onThemeModeChange}
                  options={themeSelectOptions}
                  style={THEME_SELECT_STYLE}
                />
              </Space>

              <Divider type="vertical" className="header-separator" />

              <AppButton
                className={`pin-toggle-btn ${isTopMetaPinned ? 'is-pinned' : ''}`}
                type="default"
                icon={isTopMetaPinned ? <PushpinFilled /> : <PushpinOutlined />}
                onClick={onPinToggle}
                aria-label={topMetaPinLabel}
                title={topMetaPinLabel}
              >
                {topMetaPinLabel}
              </AppButton>
            </Space>
          </div>
        </Col>
      </Row>
    </Card>
  );
}
