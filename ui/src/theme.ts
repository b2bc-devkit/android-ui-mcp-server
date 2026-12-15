/**
 * Ant Design theme configs for the app — layered dark/light token values
 * mirroring `styles/tokens.css`. Selected at runtime by `App` based on the
 * active {@link ThemeMode}.
 */

import type { ThemeConfig } from 'antd';

const FONT_FAMILY =
  '"Inter Variable", "Inter", -apple-system, "SF Pro Text", "Segoe UI", system-ui, sans-serif';
const FONT_FAMILY_CODE =
  '"JetBrains Mono Variable", ui-monospace, SFMono-Regular, Menlo, Consolas, monospace';

/** Light theme tokens for Ant Design — layered light palette. */
export const LIGHT_THEME: ThemeConfig = {
  token: {
    colorPrimary: '#2563EB',
    colorBgBase: '#F4F5F7',
    colorTextBase: '#181B20',
    colorTextSecondary: 'rgba(24,27,32,0.62)',
    colorBorder: 'rgba(0,0,0,0.14)',
    colorBorderSecondary: 'rgba(0,0,0,0.08)',
    colorError: '#DC2626',
    colorSuccess: '#059669',
    colorWarning: '#B45309',
    colorInfo: '#2563EB',
    borderRadius: 6,
    fontSize: 13,
    fontFamily: FONT_FAMILY,
    fontFamilyCode: FONT_FAMILY_CODE,
  },
  components: {
    Input: { colorBgContainer: '#ffffff' },
    Select: { colorBgContainer: '#ffffff' },
    Progress: { defaultColor: '#2563EB', remainingColor: 'rgba(0,0,0,0.06)' },
    Tooltip: { colorBgSpotlight: '#FFFFFF' },
    Modal: { titleFontSize: 13 },
  },
};

/** Dark theme tokens for Ant Design — layered dark palette. */
export const DARK_THEME: ThemeConfig = {
  token: {
    colorPrimary: '#3B82F6',
    colorBgBase: '#090A0C',
    colorTextBase: '#F3F4F6',
    colorTextSecondary: '#8A8F98',
    colorBorder: 'rgba(255,255,255,0.1)',
    colorBorderSecondary: 'rgba(255,255,255,0.06)',
    colorError: '#F87171',
    colorSuccess: '#34D399',
    colorWarning: '#FBBF24',
    colorInfo: '#60A5FA',
    borderRadius: 6,
    fontSize: 13,
    fontFamily: FONT_FAMILY,
    fontFamilyCode: FONT_FAMILY_CODE,
  },
  components: {
    Input: { colorBgContainer: '#181A20' },
    Select: { colorBgContainer: '#181A20' },
    Progress: { defaultColor: '#3B82F6', remainingColor: 'rgba(255,255,255,0.08)' },
    Tooltip: { colorBgSpotlight: '#181A20' },
    Modal: { titleFontSize: 13 },
  },
};
