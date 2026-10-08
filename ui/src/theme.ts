/**
 * Ant Design theme configs for the app — Devin IDE (Windsurf) token values.
 * Selected at runtime by `App` based on the active {@link ThemeMode}.
 */

import type { ThemeConfig } from 'antd';

/** Light theme tokens for Ant Design. */
export const LIGHT_THEME: ThemeConfig = {
  token: {
    colorPrimary: '#317CFF',
    colorBgBase: '#FCFCFC',
    colorTextBase: '#191919',
    colorTextSecondary: 'rgba(25,25,25,0.56)',
    colorBorder: 'rgba(0,0,0,0.08)',
    colorBorderSecondary: 'rgba(0,0,0,0.06)',
    colorError: '#F53B3A',
    colorSuccess: '#00A558',
    colorWarning: '#F58E3A',
    colorInfo: '#317CFF',
    borderRadius: 4,
    fontSize: 13,
    fontFamily: 'Inter, "Segoe UI", "Helvetica Neue", system-ui, sans-serif',
    fontFamilyCode: 'ui-monospace, SFMono-Regular, Menlo, Consolas, monospace',
  },
  components: {
    Input: { colorBgContainer: '#ffffff' },
    Select: { colorBgContainer: '#ffffff' },
    Progress: { defaultColor: '#317CFF', remainingColor: 'rgba(0,0,0,0.06)' },
  },
};

/** Dark theme tokens for Ant Design — Devin IDE dark palette. */
export const DARK_THEME: ThemeConfig = {
  token: {
    colorPrimary: '#4489FF',
    colorBgBase: '#141414',
    colorTextBase: 'rgba(255,255,255,0.9)',
    colorTextSecondary: 'rgba(255,255,255,0.52)',
    colorBorder: 'rgba(255,255,255,0.08)',
    colorBorderSecondary: 'rgba(255,255,255,0.04)',
    colorError: '#F53B3A',
    colorSuccess: '#00EC7E',
    colorWarning: '#F58E3A',
    colorInfo: '#49B0FF',
    borderRadius: 4,
    fontSize: 13,
    fontFamily: 'Inter, "Segoe UI", "Helvetica Neue", system-ui, sans-serif',
    fontFamilyCode: 'ui-monospace, SFMono-Regular, Menlo, Consolas, monospace',
  },
  components: {
    Input: { colorBgContainer: '#2A2A2A' },
    Select: { colorBgContainer: '#2A2A2A' },
    Progress: { defaultColor: '#4489FF', remainingColor: 'rgba(255,255,255,0.05)' },
    Tooltip: { colorBgSpotlight: '#1F1F1F' },
  },
};
