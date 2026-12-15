/**
 * `CommandPalette` — the ⌘K quick-actions overlay: a centered floating
 * panel with a search field and a keyboard-navigable list of commands
 * (theme, panels, MCP server lifecycle, logs, per-device live previews).
 * Rendered at the app root; opened via the header trigger or Ctrl/Cmd+K.
 */
import type React from 'react';
import { memo, useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { Codicon } from './ui/index.js';

/** A single executable command in the palette list. */
export interface PaletteCommand {
  /** Stable id used as the React key. */
  id: string;
  /** Localized display title. */
  title: string;
  /** Optional right-aligned hint (shortcut or detail). */
  hint?: string;
  /** Codicon name shown before the title. */
  icon?: string;
  /** Extra lowercase search text matched but never displayed. */
  keywords?: string;
  /** Execute the command. */
  run: () => void;
}

/** Props for the {@link CommandPalette} component. */
export interface CommandPaletteProps {
  /** Translation function for the active locale. */
  t: (key: string) => string;
  /** Whether the palette is visible. */
  open: boolean;
  /** Close the palette (Esc, backdrop click, after running a command). */
  onClose: () => void;
  /** Commands to search and execute. */
  commands: PaletteCommand[];
}

/**
 * Renders the command palette overlay, or `null` when closed.
 *
 * @param props - The {@link CommandPaletteProps} for the component.
 * @returns The palette element.
 */
export const CommandPalette = memo(({
  t,
  open,
  onClose,
  commands,
}: CommandPaletteProps): React.ReactElement | null => {
  const [query, setQuery] = useState('');
  const [activeIndex, setActiveIndex] = useState(0);
  const inputRef = useRef<HTMLInputElement>(null);
  const listRef = useRef<HTMLDivElement>(null);

  // Reset the search state every time the palette opens, and focus the field.
  useEffect(() => {
    if (open) {
      setQuery('');
      setActiveIndex(0);
      // Focus after the overlay has painted so the input is actually visible.
      requestAnimationFrame(() => inputRef.current?.focus());
    }
  }, [open]);

  const filtered = useMemo(() => {
    const needle = query.trim().toLowerCase();
    if (!needle) return commands;
    return commands.filter((cmd) => {
      const haystack = `${cmd.title} ${cmd.keywords ?? ''}`.toLowerCase();
      return needle.split(/\s+/).every((part) => haystack.includes(part));
    });
  }, [commands, query]);

  // Clamp the active row when filtering shrinks the list.
  useEffect(() => {
    setActiveIndex((prev) => Math.min(prev, Math.max(0, filtered.length - 1)));
  }, [filtered.length]);

  const runCommand = useCallback(
    (cmd: PaletteCommand) => {
      onClose();
      cmd.run();
    },
    [onClose],
  );

  const handleKeyDown = useCallback(
    (event: React.KeyboardEvent) => {
      if (event.key === 'Escape') {
        event.preventDefault();
        onClose();
      } else if (event.key === 'ArrowDown') {
        event.preventDefault();
        setActiveIndex((prev) => Math.min(prev + 1, filtered.length - 1));
      } else if (event.key === 'ArrowUp') {
        event.preventDefault();
        setActiveIndex((prev) => Math.max(prev - 1, 0));
      } else if (event.key === 'Enter') {
        event.preventDefault();
        const cmd = filtered[activeIndex];
        if (cmd) runCommand(cmd);
      }
    },
    [filtered, activeIndex, onClose, runCommand],
  );

  // Keep the active row in view while navigating with the keyboard.
  useEffect(() => {
    const list = listRef.current;
    const row = list?.querySelector('.command-palette-row.is-active');
    if (list && row instanceof HTMLElement) {
      const rowTop = row.offsetTop;
      const rowBottom = rowTop + row.offsetHeight;
      if (rowTop < list.scrollTop) {
        list.scrollTop = rowTop;
      } else if (rowBottom > list.scrollTop + list.clientHeight) {
        list.scrollTop = rowBottom - list.clientHeight;
      }
    }
  }, [activeIndex]);

  const handleInputChange = useCallback((event: React.ChangeEvent<HTMLInputElement>) => {
    setQuery(event.target.value);
    setActiveIndex(0);
  }, []);

  if (!open) return null;

  return (
    <div className="command-palette-overlay">
      <button
        type="button"
        className="command-palette-backdrop"
        onClick={onClose}
        aria-label={t('close')}
        data-testid="command-palette-backdrop"
      />
      <dialog
        className="command-palette-panel"
        onKeyDown={handleKeyDown}
        open
        aria-label={t('commandPalettePlaceholder')}
      >
        <div className="command-palette-input-row">
          <Codicon name="search" className="command-palette-input-icon" />
          <input
            ref={inputRef}
            type="text"
            className="command-palette-input"
            placeholder={t('commandPalettePlaceholder')}
            value={query}
            onChange={handleInputChange}
            spellCheck={false}
            data-testid="command-palette-input"
          />
          <kbd className="command-palette-esc-kbd">esc</kbd>
        </div>
        <div className="command-palette-list" ref={listRef}>
          {filtered.length === 0 ? (
            <div className="command-palette-empty">{t('commandPaletteEmpty')}</div>
          ) : (
            filtered.map((cmd, index) => (
              <button
                key={cmd.id}
                type="button"
                className={`command-palette-row ${index === activeIndex ? 'is-active' : ''}`}
                onMouseEnter={() => setActiveIndex(index)}
                onClick={() => runCommand(cmd)}
              >
                {cmd.icon ? (
                  <Codicon name={cmd.icon} className="command-palette-row-icon" />
                ) : null}
                <span className="command-palette-row-title">{cmd.title}</span>
                {cmd.hint ? <span className="command-palette-row-hint">{cmd.hint}</span> : null}
              </button>
            ))
          )}
        </div>
      </dialog>
    </div>
  );
});
