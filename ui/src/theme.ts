/**
 * Ant Design theme configs for the app — layered dark/light token values
 * mirroring `styles/tokens.css`. Selected at runtime by `App` based on the
 * active {@link ThemeMode}.
 */

import type { ThemeConfig } from 'antd';

const FONT_FAMILY =
  '-apple-system, BlinkMacSystemFont, "SF Pro Text", "Inter Variable", "Inter", "Segoe UI", system-ui, sans-serif';
const FONT_FAMILY_CODE =
  '"SF Mono", "JetBrains Mono Variable", ui-monospace, SFMono-Regular, Menlo, Consolas, monospace';

/** Light theme tokens for Ant Design — layered light palette. */
export const LIGHT_THEME: ThemeConfig = {
  token: {
    colorPrimary: '#2563EB',
    colorBgBase: '#E8EBF0',
    colorTextBase: '#171B22',
    colorTextSecondary: '#5B6472',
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
    Input: { colorBgContainer: '#FFFFFF', controlHeight: 30 },
    Select: { colorBgContainer: '#FFFFFF', controlHeight: 30 },
    Progress: { defaultColor: '#2563EB', remainingColor: 'rgba(0,0,0,0.06)' },
    Tooltip: { colorBgSpotlight: '#FFFFFF' },
    Modal: { titleFontSize: 13 },
  },
};

/** Dark theme tokens for Ant Design — layered dark palette. */
export const DARK_THEME: ThemeConfig = {
  token: {
    colorPrimary: '#3B82F6',
    colorBgBase: '#0B0D11',
    colorTextBase: '#ECEFF4',
    colorTextSecondary: '#9AA4B2',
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
    Input: { colorBgContainer: '#1A1E26', controlHeight: 30 },
    Select: { colorBgContainer: '#1A1E26', controlHeight: 30 },
    Progress: { defaultColor: '#3B82F6', remainingColor: '#1A1E26' },
    Tooltip: { colorBgSpotlight: '#1A1E26' },
    Modal: { titleFontSize: 13 },
  },
};
