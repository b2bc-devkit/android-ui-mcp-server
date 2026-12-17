/**
 * Codicon compatibility wrapper around Lucide SVG icons.
 *
 * The app previously used VS Code's codicon font. The premium UI system uses
 * one SVG family instead: every glyph rendered through this component is a
 * Lucide icon with a 1.5px round-capped stroke. The component and CSS class
 * names intentionally stay unchanged so feature code, selectors and tests do
 * not need a broad rename; `name` remains the legacy codicon alias and is
 * mapped to its Lucide equivalent here.
 */

import type { CSSProperties, MouseEventHandler } from 'react';
import { useMemo } from 'react';
import {
  AppWindow,
  ArrowDown,
  ArrowLeft,
  ArrowRight,
  Bot,
  Bug,
  Cable,
  Camera,
  Check,
  ChevronDown,
  ChevronRight,
  ChevronUp,
  CircleAlert,
  CircleCheck,
  CircleCheckBig,
  CirclePlay,
  CircleStop,
  CircleX,
  CloudDownload,
  Copy,
  Database,
  Ellipsis,
  Eye,
  Footprints,
  History,
  Home,
  Info,
  KeyRound,
  Link,
  List,
  ListX,
  LoaderCircle,
  Lock,
  type LucideIcon,
  Minus,
  Monitor,
  MousePointerClick,
  Network,
  PanelLeft,
  PanelRight,
  PanelTop,
  Pencil,
  Plug,
  Plus,
  Power,
  RadioTower,
  RefreshCw,
  RotateCcw,
  ScrollText,
  Search,
  Settings,
  Server,
  Smartphone,
  Square,
  SunMoon,
  Terminal,
  Trash2,
  TriangleAlert,
  Undo2,
  Unplug,
  Usb,
  Video,
  Wifi,
  Wrench,
  X,
  Zap,
} from 'lucide-react';

const ICONS: Record<string, LucideIcon> = {
  add: Plus,
  'app-window': AppWindow,
  'arrow-down': ArrowDown,
  'arrow-left': ArrowLeft,
  'arrow-right': ArrowRight,
  bug: Bug,
  check: Check,
  'chrome-maximize': Square,
  'chrome-restore': Copy,
  'chevron-down': ChevronDown,
  'chevron-right': ChevronRight,
  'chevron-up': ChevronUp,
  'chrome-close': X,
  'chrome-minimize': Minus,
  'circle-x': CircleX,
  'clear-all': ListX,
  close: X,
  'cloud-download': CloudDownload,
  'color-mode': SunMoon,
  copy: Copy,
  database: Database,
  'debug-disconnect': Unplug,
  'debug-restart': RotateCcw,
  'debug-stop': CircleStop,
  'device-camera': Camera,
  'device-camera-video': Video,
  'device-desktop': Monitor,
  'device-mobile': Smartphone,
  discard: Undo2,
  ellipsis: Ellipsis,
  error: CircleAlert,
  eye: Eye,
  footprints: Footprints,
  gear: Settings,
  history: History,
  home: Home,
  info: Info,
  key: KeyRound,
  'layout-sidebar-left': PanelLeft,
  'layout-sidebar-right': PanelRight,
  link: Link,
  'list-unordered': List,
  loading: LoaderCircle,
  lock: Lock,
  'mouse-pointer-click': MousePointerClick,
  network: Network,
  pass: CircleCheck,
  'panel-top': PanelTop,
  'pass-filled': CircleCheckBig,
  pencil: Pencil,
  'play-circle': CirclePlay,
  plug: Plug,
  'radio-tower': RadioTower,
  refresh: RefreshCw,
  robot: Bot,
  'scroll-text': ScrollText,
  search: Search,
  server: Server,
  'settings-gear': Settings,
  'stop-circle': Power,
  sync: RefreshCw,
  terminal: Terminal,
  tools: Wrench,
  trash: Trash2,
  usb: Usb,
  'vm-connect': Cable,
  warning: TriangleAlert,
  wifi: Wifi,
  zap: Zap,
};

export interface CodiconProps {
  /** Legacy codicon alias, mapped to one Lucide SVG icon. */
  name: string;
  /** Continuous rotation (spinner affordance), like antd's `spin` prop. */
  spin?: boolean;
  /** Static rotation in degrees, like antd's `rotate` prop. */
  rotate?: number;
  className?: string;
  style?: CSSProperties;
  onClick?: MouseEventHandler<SVGSVGElement>;
}

export function Codicon({ name, spin, rotate, className, style, onClick }: CodiconProps) {
  const Icon = ICONS[name] ?? Info;
  const mergedStyle = useMemo(
    () =>
      rotate !== undefined ? { ...style, transform: `rotate(${rotate}deg)` } : style,
    [rotate, style],
  );
  return (
    <Icon
      className={`codicon codicon-${name}${spin ? ' codicon-modifier-spin' : ''}${
        className ? ` ${className}` : ''
      }`}
      style={mergedStyle}
      onClick={onClick}
      strokeWidth={1.5}
      aria-hidden="true"
    />
  );
}
