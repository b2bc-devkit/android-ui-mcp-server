/**
 * `useCollapsedSections` — collapse/expand state for every tool window.
 *
 * Holds a `collapsed` map keyed by section id plus a `manuallyToggled` map
 * recording which sections the user touched (so the auto-collapse rules for
 * agents/tools/wizard don't override a manual choice).
 */

import { useCallback, useEffect, useRef, useState } from 'react';
import type { Snapshot } from '../types.js';

/**
 * Return value of {@link useCollapsedSections}.
 */
export interface CollapsedSections {
  /** Per-section collapsed state (missing key = expanded). */
  collapsed: Record<string, boolean>;
  /** Toggle a section and mark it as manually controlled. */
  toggleSection: (key: string) => void;
  /** Expand a section without marking it manually toggled. */
  expandSection: (key: string) => void;
}

/**
 * Hook managing section collapse state and the auto-collapse rules.
 *
 * @param snapshot - Current diagnostic snapshot (drives auto-collapse).
 * @param wizardLocked - Whether the wizard is locked by active sessions.
 * @returns The {@link CollapsedSections} bundle.
 */
export function useCollapsedSections(
  snapshot: Snapshot,
  wizardLocked: boolean,
): CollapsedSections {
  const [collapsedSections, setCollapsedSections] = useState<Record<string, boolean>>({
    about: true,
    setup: true,
  });
  const [manuallyToggled, setManuallyToggled] = useState<Record<string, boolean>>({});

  const toggleSection = useCallback((key: string) => {
    setCollapsedSections((prev) => ({ ...prev, [key]: !prev[key] }));
    setManuallyToggled((prev) => ({ ...prev, [key]: true }));
  }, []);

  const expandSection = useCallback((key: string) => {
    setCollapsedSections((prev) => ({ ...prev, [key]: false }));
    setManuallyToggled((prev) => ({ ...prev, [key]: true }));
  }, []);

  // Auto-collapse the agents section when empty and auto-expand when agents appear.
  const prevAgentCountRef = useRef<number | null>(null);
  useEffect(() => {
    if (manuallyToggled.agents) return;
    const currentCount = snapshot.aiAgents.length;
    const prevCount = prevAgentCountRef.current;
    if (prevCount === null) {
      setCollapsedSections((prev) => ({ ...prev, agents: currentCount === 0 }));
    } else if (currentCount > 0 && prevCount === 0) {
      setCollapsedSections((prev) => ({ ...prev, agents: false }));
    }
    prevAgentCountRef.current = currentCount;
  }, [snapshot.aiAgents.length, manuallyToggled.agents]);

  // Auto-collapse the tools section when no tool is in use and auto-expand when any tool is in use.
  const prevToolsInUseRef = useRef<boolean | null>(null);
  useEffect(() => {
    if (manuallyToggled.tools) return;
    const anyToolInUse = snapshot.activeTools.some((tool) => tool.inUse);
    const prevInUse = prevToolsInUseRef.current;
    if (prevInUse === null) {
      setCollapsedSections((prev) => ({ ...prev, tools: !anyToolInUse }));
    } else if (anyToolInUse && !prevInUse) {
      setCollapsedSections((prev) => ({ ...prev, tools: false }));
    }
    prevToolsInUseRef.current = anyToolInUse;
  }, [snapshot.activeTools, manuallyToggled.tools]);

  // Auto-collapse the Wizard section when it becomes locked (active sessions
  // present), and auto-expand it when it becomes active again. Only reacts to
  // the locked/unlocked transition so manual toggles by the user are preserved
  // otherwise.
  useEffect(() => {
    if (manuallyToggled.wizard) return;
    setCollapsedSections((prev) => {
      const isCurrentlyCollapsed = Boolean(prev.wizard);
      if (wizardLocked && !isCurrentlyCollapsed) {
        return { ...prev, wizard: true };
      }
      if (!wizardLocked && isCurrentlyCollapsed) {
        return { ...prev, wizard: false };
      }
      return prev;
    });
  }, [wizardLocked, manuallyToggled.wizard]);

  return { collapsed: collapsedSections, toggleSection, expandSection };
}
