/**
 * Ant Design theme configs for the app — JetBrains New UI token values.
 * Selected at runtime by `App` based on the active {@link ThemeMode}.
 */

import type { ThemeConfig } from 'antd';

/** Light theme tokens for Ant Design. */
export const LIGHT_THEME: ThemeConfig = {
  token: {
    colorPrimary: '#3574F0',
    colorBgBase: '#F7F8FA',
    colorTextBase: '#1E1F22',
    colorTextSecondary: '#4C5057',
    colorBorder: '#D4D6DA',
    colorBorderSecondary: '#E0E1E4',
    borderRadius: 4,
    fontSize: 12,
    fontFamily: 'Inter, "Segoe UI", "Helvetica Neue", system-ui, sans-serif',
    fontFamilyCode: '"JetBrains Mono", ui-monospace, SFMono-Regular, Menlo, Consolas, monospace',
  },
  components: {
    Input: { colorBgContainer: '#ffffff' },
    Select: { colorBgContainer: '#ffffff' },
    Progress: { defaultColor: '#3574F0', remainingColor: '#E4E6EA' },
  },
};

/** Dark theme tokens for Ant Design — JetBrains New UI dark palette. */
export const DARK_THEME: ThemeConfig = {
  token: {
    colorPrimary: '#3574F0',
    colorBgBase: '#1E1F22',
    colorTextBase: '#DFE1E5',
    colorTextSecondary: '#9DA0A8',
    colorBorder: '#43454A',
    colorBorderSecondary: '#393B40',
    borderRadius: 4,
    fontSize: 12,
    fontFamily: 'Inter, "Segoe UI", "Helvetica Neue", system-ui, sans-serif',
    fontFamilyCode: '"JetBrains Mono", ui-monospace, SFMono-Regular, Menlo, Consolas, monospace',
  },
  components: {
    Input: { colorBgContainer: '#1E1F22' },
    Select: { colorBgContainer: '#1E1F22' },
    Progress: { defaultColor: '#3574F0', remainingColor: '#35373B' },
    Tooltip: { colorBgSpotlight: '#161719' },
  },
};
