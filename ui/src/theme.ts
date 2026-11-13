/**
 * Ant Design theme configs for the app — Devin IDE (Windsurf) token values.
 * Selected at runtime by `App` based on the active {@link ThemeMode}.
 */

import type { ThemeConfig } from 'antd';

/** Light theme tokens for Ant Design — Devin IDE "Light 2026" palette. */
export const LIGHT_THEME: ThemeConfig = {
  token: {
    colorPrimary: '#0069CC',
    colorBgBase: '#FFFFFF',
    colorTextBase: '#202020',
    colorTextSecondary: 'rgba(32,32,32,0.6)',
    colorBorder: '#D8D8D8',
    colorBorderSecondary: '#E0E0E3',
    colorError: '#AD0707',
    colorSuccess: '#388A34',
    colorWarning: '#BF8803',
    colorInfo: '#0069CC',
    borderRadius: 4,
    fontSize: 13,
    fontFamily: '"Segoe WPC", "Segoe UI", -apple-system, "Helvetica Neue", system-ui, sans-serif',
    fontFamilyCode: 'ui-monospace, SFMono-Regular, Menlo, Consolas, monospace',
  },
  components: {
    Input: { colorBgContainer: '#ffffff' },
    Select: { colorBgContainer: '#ffffff' },
    Progress: { defaultColor: '#0069CC', remainingColor: 'rgba(0,0,0,0.06)' },
    Tooltip: { colorBgSpotlight: '#FAFAFD' },
    Modal: { titleFontSize: 13 },
  },
};

/** Dark theme tokens for Ant Design — Devin IDE "Dark 2026" palette. */
export const DARK_THEME: ThemeConfig = {
  token: {
    colorPrimary: '#3994BC',
    colorBgBase: '#121314',
    colorTextBase: '#bfbfbf',
    colorTextSecondary: '#8C8C8C',
    colorBorder: '#333536',
    colorBorderSecondary: '#2A2B2C',
    colorError: '#F48771',
    colorSuccess: '#86CF86',
    colorWarning: '#E5BA7D',
    colorInfo: '#48A0C7',
    borderRadius: 4,
    fontSize: 13,
    fontFamily: '"Segoe WPC", "Segoe UI", -apple-system, "Helvetica Neue", system-ui, sans-serif',
    fontFamilyCode: 'ui-monospace, SFMono-Regular, Menlo, Consolas, monospace',
  },
  components: {
    Input: { colorBgContainer: '#191A1B' },
    Select: { colorBgContainer: '#191A1B' },
    Progress: { defaultColor: '#3994BC', remainingColor: '#2A2B2C' },
    Tooltip: { colorBgSpotlight: '#202122' },
    Modal: { titleFontSize: 13 },
  },
};
