/**
 * Header component for the admin UI — the unified titlebar.
 *
 * One 40px strip that *is* the window chrome: on Windows the native
 * titlebar is gone (`decorations(false)` in `create_main_window`), so this
 * bar carries the drag areas and the min/max/close controls; on macOS the
 * native traffic lights float over it (overlay title style), so the left
 * side just leaves room for them. Dragging uses `startDragging` on
 * dedicated spacer zones so interactive controls never drag accidentally.
 *
 * Left: left-pane toggle. Center: the command palette trigger filling the
 * otherwise dead space. Right: the MCP server status pill, the settings
 * gear (language + theme), the right-pane toggle and — on Windows — the
 * window controls.
 */
import type React from 'react';
import { useCallback, useEffect, useState } from 'react';
import { nativeClient } from '../nativeClient.js';
import { Codicon, IconButton } from './ui/index.js';

const IS_MAC = /mac/i.test(globalThis.navigator?.platform ?? '');
const IS_WINDOWS = /win/i.test(globalThis.navigator?.platform ?? '');

/**
 * Props for the {@link Header} component.
 */
export interface HeaderProps {
  /** Translation function for the active locale. */
  t: (key: string) => string;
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
  /** Open the command palette (center trigger). */
  onOpenCommandPalette: () => void;
  /** The MCP server status pill control. */
  mcpControl?: React.ReactNode;
  /** The settings gear control (language + theme). */
  settingsControl?: React.ReactNode;
}

/**
 * Renders the application top bar.
 *
 * @param props - The {@link HeaderProps} for the component.
 * @returns The top bar JSX element.
 */
export function Header({
  t,
  leftPaneCollapsed,
  onToggleLeftPane,
  rightPaneCollapsed,
  onToggleRightPane,
  dockRearranged,
  onResetDockLayout,
  onOpenCommandPalette,
  mcpControl,
  settingsControl,
}: HeaderProps): React.ReactElement {
  const shortcutHint = IS_MAC ? '⌘K' : 'Ctrl+K';
  const [isMaximized, setIsMaximized] = useState(false);

  // Track the maximized state for the restore/maximize glyph. Seed once and
  // keep in sync through the resize listener — snapping outside the button
  // (Win+ arrows, snap zones) is picked up the same way.
  useEffect(() => {
    if (!IS_WINDOWS) return undefined;
    let disposed = false;
    nativeClient
      .appWindow()
      .isMaximized()
      .then((value) => {
        if (!disposed) setIsMaximized(value);
      })
      .catch(() => {});
    const unlisten = nativeClient.appWindow().onResized(() => {
      nativeClient
        .appWindow()
        .isMaximized()
        .then(setIsMaximized)
        .catch(() => {});
    });
    return () => {
      disposed = true;
      unlisten.then((fn) => fn()).catch(() => {});
    };
  }, []);

  const onResetDockLayoutClick = useCallback(() => {
    console.debug('[Header] action: reset dock layout');
    onResetDockLayout();
  }, [onResetDockLayout]);

  const onDragMouseDown = useCallback((e: React.MouseEvent) => {
    if (e.button !== 0) return;
    nativeClient.appWindow().startDragging().catch(() => {});
  }, []);

  const onDragDoubleClick = useCallback(() => {
    nativeClient.appWindow().toggleMaximize().catch(() => {});
  }, []);

  const onMinimizeClick = useCallback(() => {
    nativeClient.appWindow().minimize().catch(() => {});
  }, []);

  const onToggleMaximizeClick = useCallback(() => {
    nativeClient.appWindow().toggleMaximize().catch(() => {});
  }, []);

  const onCloseClick = useCallback(() => {
    // The backend intercepts CloseRequested and hides to tray — exactly the
    // behavior the native close button had.
    nativeClient.appWindow().close().catch(() => {});
  }, []);

  const dragProps = {
    onMouseDown: onDragMouseDown,
    onDoubleClick: onDragDoubleClick,
  };

  return (
    <header className={`topbar top-meta-card${IS_MAC ? ' is-mac-chrome' : ''}`}>
      {IS_MAC ? <div className="chrome-traffic-inset" {...dragProps} /> : null}

      <div className="topbar-brand">
        <IconButton
          icon={<Codicon name="layout-sidebar-left" />}
          onClick={onToggleLeftPane}
          title={leftPaneCollapsed ? 'Show tool window' : 'Hide tool window'}
          className={leftPaneCollapsed ? '' : 'is-active'}
          testId="toggle-left-pane"
        />
      </div>

      <div className="chrome-drag" {...dragProps} />

      <button
        type="button"
        className="command-palette-trigger"
        onClick={onOpenCommandPalette}
        data-testid="command-palette-trigger"
        aria-label={t('commandPalettePlaceholder')}
      >
        <Codicon name="search" className="command-palette-trigger-icon" />
        <span className="command-palette-trigger-text">{t('commandPalettePlaceholder')}</span>
        <kbd className="command-palette-trigger-kbd">{shortcutHint}</kbd>
      </button>

      <div className="chrome-drag is-flex" {...dragProps} />

      <div className="topbar-controls">
        {dockRearranged ? (
          <IconButton
            icon={<Codicon name="discard" />}
            onClick={onResetDockLayoutClick}
            title={t('restoreDefaultLayout')}
            testId="reset-dock-layout"
          />
        ) : null}
        {mcpControl}
        {settingsControl}
        <IconButton
          icon={<Codicon name="layout-sidebar-right" />}
          onClick={onToggleRightPane}
          title={rightPaneCollapsed ? 'Show tool window' : 'Hide tool window'}
          className={rightPaneCollapsed ? '' : 'is-active'}
          testId="toggle-right-pane"
        />
      </div>

      {IS_WINDOWS ? (
        <div className="chrome-window-controls">
          <button
            type="button"
            className="chrome-win-btn"
            onClick={onMinimizeClick}
            aria-label={t('chromeMinimize')}
            data-testid="chrome-minimize"
          >
            <Codicon name="chrome-minimize" />
          </button>
          <button
            type="button"
            className="chrome-win-btn"
            onClick={onToggleMaximizeClick}
            aria-label={isMaximized ? t('chromeRestore') : t('chromeMaximize')}
            data-testid="chrome-maximize"
          >
            <Codicon name={isMaximized ? 'chrome-restore' : 'chrome-maximize'} />
          </button>
          <button
            type="button"
            className="chrome-win-btn is-close"
            onClick={onCloseClick}
            aria-label={t('chromeClose')}
            data-testid="chrome-close"
          >
            <Codicon name="chrome-close" />
          </button>
        </div>
      ) : null}
    </header>
  );
}
