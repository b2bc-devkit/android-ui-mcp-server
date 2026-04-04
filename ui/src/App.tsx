import { useEffect, useMemo, useRef, useState } from 'react';
import ReactMarkdown from 'react-markdown';
import remarkGfm from 'remark-gfm';
import {
  Alert,
  Badge,
  Button,
  Card,
  Col,
  Collapse,
  ConfigProvider,
  Divider,
  Input,
  Progress,
  Radio,
  Row,
  Select,
  Space,
  Spin,
  Steps,
  Switch,
  Tag,
  Typography
} from 'antd';
import {
  CheckCircleFilled,
  CopyOutlined,
  DeleteOutlined,
  PushpinFilled,
  PushpinOutlined,
  SyncOutlined,
  WifiOutlined
} from '@ant-design/icons';
import type { ThemeConfig } from 'antd';
import SimpleBar from 'simplebar-react';
import type SimpleBarCore from 'simplebar-core';
import { io, Socket } from 'socket.io-client';
import { useQuery } from '@tanstack/react-query';
import appLogo from '../../assets/icons/android-ui-mcp-server-64.png';
import { localizeToolDescription } from './toolDescriptions';


const SETUP_PHASES = [
  'init',
  'waiting-choice',
  'waiting-pairing-method',
  'discovering-pairing-endpoint',
  'pairing',
  'discovering-connect-endpoint',
  'waiting-connect-endpoint',
  'waiting-manual-fallback',
  'completed',
  'finished',
  'timeout',
  'error'
] as const;

type SetupPhase = (typeof SETUP_PHASES)[number];

type SetupStatusLevel = 'info' | 'warn' | 'error';
type TransportChoice = 'usb' | 'wifi' | null;
type PairingMethodChoice = 'qr' | 'manual' | null;
type ThemeMode = 'light' | 'dark';
type PinLabelKey = 'pin' | 'unpin';

const CONNECT_LOOKUP_INFO_MIN_VISIBLE_MS = 2000;
const CONNECT_LOOKUP_INFO_FADE_OUT_MS = 320;

const escapeRegex = (value: string): string => value.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
const SETUP_PHASE_PREFIX_REGEX = new RegExp(
  `^(${SETUP_PHASES.map(escapeRegex).join('|')}):\\s*(.*)$`,
  'i'
);

type Snapshot = {
  phase: SetupPhase;
  statusLevel: SetupStatusLevel;
  statusMessage: string;
  elapsedMs: number;
  timeoutMs: number;
  logs: string[];
  highlightConnectManual: boolean;
  showConnectStep: boolean;
  transport: TransportChoice;
  pairingMethod: PairingMethodChoice;
  suggestedConnectAddress?: string;
  activeSessions: Array<{
    id: string;
    transport: 'usb' | 'wifi';
    state: 'connected' | 'pending';
    source?: 'wizard' | 'detected';
    label: string;
    serial?: string;
    endpoint?: string;
    online?: boolean;
  }>;
  activeTools: Array<{
    name: string;
    description: string;
    activeInvocations: number;
    inUse: boolean;
    lastStartedAt?: number;
    lastFinishedAt?: number;
    lastRequestArgs?: Record<string, unknown>;
    lastResult?: Record<string, unknown>;
    invocationHistory?: Array<{
      invocationId: number;
      agentId?: string;
      agentLabel?: string;
      startedAt: number;
      endedAt: number;
      elapsedMs: number;
      success: boolean;
      requestArgs?: Record<string, unknown>;
      result?: Record<string, unknown>;
    }>;
  }>;
  aiAgents: Array<{
    id: string;
    label: string;
    activeInvocations: number;
    activeTools: string[];
    inUse: boolean;
    lastSeenAt: number;
  }>;
  toolProgress?: Array<{
    invocationId: number;
    toolName: string;
    stage: string;
    transferredBytes: number;
    totalBytes: number;
    startedAt: number;
    completedAt?: number;
    requestArgs?: Record<string, unknown>;
    responseResult?: Record<string, unknown>;
  }>;
};

type BootstrapPayload = {
  qrImageDataUrl: string;
  serviceName: string;
  adb?: {
    installed: boolean;
    version?: string;
    message?: string;
  };
  diagnostics: Snapshot;
};

const EMPTY_SNAPSHOT: Snapshot = {
  phase: 'init',
  statusLevel: 'info',
  statusMessage: 'Inicjalizacja...',
  elapsedMs: 0,
  timeoutMs: 0,
  logs: ['[INFO] Oczekiwanie na status...'],
  highlightConnectManual: false,
  showConnectStep: false,
  transport: null,
  pairingMethod: null,
  activeSessions: [],
  activeTools: [],
  aiAgents: [],
  toolProgress: []
};

const getSessionDedupKey = (session: Snapshot['activeSessions'][number]): string => {
  if (session.transport === 'usb') {
    return `usb:${session.serial || session.label}`;
  }

  const endpointLike = [session.endpoint, session.serial].find((value): value is string => (
    typeof value === 'string' && value.trim().length > 0 && value.includes(':')
  ));

  return endpointLike ? `wifi:${endpointLike}` : `wifi:${session.label}`;
};

const dedupeSessions = (sessions: Snapshot['activeSessions']): Snapshot['activeSessions'] => {
  const deduped = new Map<string, Snapshot['activeSessions'][number]>();

  for (const session of sessions) {
    const key = getSessionDedupKey(session);
    const existing = deduped.get(key);

    if (!existing) {
      deduped.set(key, session);
      continue;
    }

    const preferIncoming = Number(Boolean(session.online)) * 100
      + Number(session.state === 'connected') * 10
      + session.label.length
      >= Number(Boolean(existing.online)) * 100
        + Number(existing.state === 'connected') * 10
        + existing.label.length;

    deduped.set(key, preferIncoming ? { ...existing, ...session } : { ...session, ...existing });
  }

  return Array.from(deduped.values());
};

const normalizeSnapshot = (value?: Partial<Snapshot>): Snapshot => ({
  ...EMPTY_SNAPSHOT,
  ...value,
  logs: Array.isArray(value?.logs) ? value!.logs.slice(-1000) : [...EMPTY_SNAPSHOT.logs],
  activeSessions: Array.isArray(value?.activeSessions) ? dedupeSessions([...value!.activeSessions]) : [],
  activeTools: Array.isArray(value?.activeTools) ? [...value!.activeTools] : [],
  aiAgents: Array.isArray(value?.aiAgents) ? [...value!.aiAgents] : [],
  toolProgress: Array.isArray(value?.toolProgress) ? [...value!.toolProgress] : []
});

export function App() {
  const [snapshot, setSnapshot] = useState<Snapshot>(EMPTY_SNAPSHOT);
  const [qrImage, setQrImage] = useState('');
  const [serviceName, setServiceName] = useState('');
  const [socketState, setSocketState] = useState<'connecting' | 'connected' | 'error' | 'inactive'>('connecting');
  const [pairingIp, setPairingIp] = useState('');
  const [pairingPort, setPairingPort] = useState('');
  const [pairingCode, setPairingCode] = useState('');
  const [connectIp, setConnectIp] = useState('');
  const [connectPort, setConnectPort] = useState('');
  const [manualStatus, setManualStatus] = useState('');
  const [adbRuntime, setAdbRuntime] = useState<{ installed: boolean; version?: string; message?: string } | null>(null);
  const [activeLocale, setActiveLocale] = useState('pl');
  const [themeMode, setThemeMode] = useState<ThemeMode>('dark');
  const [isTopMetaPinned, setIsTopMetaPinned] = useState(true);
  const [isTopMetaSticky, setIsTopMetaSticky] = useState(false);
  const [isDiagnosticsPinned, setIsDiagnosticsPinned] = useState(true);
  const [autoScrollEnabled, setAutoScrollEnabled] = useState(true);
  const [connectLookupInfoVisible, setConnectLookupInfoVisible] = useState(false);
  const [connectLookupInfoFadingOut, setConnectLookupInfoFadingOut] = useState(false);
  const [sessionActionInFlight, setSessionActionInFlight] = useState<string | null>(null);
  const [expandedToolKeys, setExpandedToolKeys] = useState<string[]>([]);
  const [toolMdCache, setToolMdCache] = useState<Record<string, string | null>>({});
  const [quickConnectIp, setQuickConnectIp] = useState('');
  const [quickConnectPort, setQuickConnectPort] = useState('');
  const [nowMs, setNowMs] = useState(() => Date.now());
  const socketRef = useRef<Socket | null>(null);
  const socketStateRef = useRef<'connecting' | 'connected' | 'error' | 'inactive'>('connecting');
  const transportRef = useRef<TransportChoice>(null);
  const consoleSimpleBarRef = useRef<SimpleBarCore | null>(null);
  const connectLookupInfoStartRef = useRef<number | null>(null);
  const connectLookupInfoHideTimeoutRef = useRef<number | null>(null);
  const connectLookupInfoFadeTimeoutRef = useRef<number | null>(null);
  const autoSubmittedConnectEndpointRef = useRef<string | null>(null);
  const wizardAutoResetSessionRef = useRef<string | null>(null);
  const [setupCompletedBannerVisible, setSetupCompletedBannerVisible] = useState(false);
  const isFinished = snapshot.phase === 'finished' || snapshot.phase === 'completed';
  const hasTrackedSessions = snapshot.activeSessions.length > 0;
  const showServerControls = hasTrackedSessions || (isFinished && (
    (snapshot.transport === 'wifi' || snapshot.transport === 'usb')
  ));

  const I18N = useMemo(() => ({
    pl: {
      title: 'Android UI MCP Server',
      language: 'Język',
      theme: 'Motyw',
      pin: 'Przypnij',
      unpin: 'Odepnij',
      appLogoAlt: 'Logo Android UI MCP Server',
      qrImageAlt: 'Kod QR parowania ADB WiFi',
      light: 'Jasny',
      dark: 'Ciemny',
      progress: 'Postęp',
      wizard: 'Kreator',
      diagnostics: 'Diagnostyka',
      socket: 'Socket',
      socketInactiveUsb: 'nieaktywny (USB)',
      socketConnecting: 'łączenie',
      socketConnected: 'połączono',
      socketErrorState: 'błąd',
      socketInactive: 'nieaktywny',
      levelInfo: 'INFO',
      levelWarn: 'OSTRZEŻENIE',
      levelError: 'BŁĄD',
      phaseInit: 'inicjalizacja',
      phaseWaitingChoice: 'oczekiwanie na wybór',
      phaseWaitingPairingMethod: 'oczekiwanie na metodę parowania',
      phaseDiscoveringPairingEndpoint: 'szukanie endpointu parowania',
      phasePairing: 'parowanie',
      phaseDiscoveringConnectEndpoint: 'szukanie endpointu connect',
      phaseWaitingConnectEndpoint: 'oczekiwanie na endpoint connect',
      phaseWaitingManualFallback: 'oczekiwanie na fallback ręczny',
      phaseCompleted: 'zakończono',
      phaseFinished: 'finalizacja',
      phaseTimeout: 'timeout',
      phaseError: 'błąd',
      adbVersion: 'ADB',
      adbMissing: 'Brak ADB w systemie',
      phase: 'Faza',
      time: 'Czas',
      timeout: 'Timeout',
      lastPoll: 'Ostatni poll',
      chooseTransport: 'Krok 1: wybierz transport',
      usb: 'Kabel USB',
      wifi: 'WiFi',
      choosePairing: 'Krok 2 (WiFi): wybierz metodę parowania',
      usbConnectStep: 'Krok 2 (USB): połącz przez ADB',
      usbConnectHint: 'Podłącz telefon kablem USB, zaakceptuj debugowanie USB i kliknij Connect.',
      usbConnectButton: 'Connect przez USB',
      usbRetryBadge: 'Próba #{attempt}',
      qr: 'Kod QR',
      manual: 'Ręczna',
      skipPairing: 'Pomiń (już sparowane)',
      qrStep: 'Krok 3 (QR): zeskanuj kod',
      loadingQr: 'Ładowanie kodu QR...',
      serviceName: 'Nazwa usługi',
      manualStep: 'Krok 3 (Ręczna): uzupełnij IP/PORT/KOD',
      pairingIpPlaceholder: 'np. 192.168.1.17',
      pairingPortPlaceholder: 'np. 39483',
      pairingCodePlaceholder: 'np. 466476',
      pairManual: 'Paruj ręcznie',
      connectStep: 'Krok 4: końcowe IP i PORT połączenia',
      connectIpPlaceholder: 'np. 192.168.1.17',
      connectPortPlaceholder: 'np. 41103',
      submitConnect: 'Użyj wartości connect',
      connectLookupPending: 'Wyszukiwanie IP i PORT connect...',
      connectLookupFailedManual: 'Nie udało się znaleźć IP i PORT. Wpisz wartości ręcznie.',
      finished: 'Setup zakończony poprawnie',
      activeSessions: 'Aktywne sesje',
      noActiveSessions: 'Brak aktywnych sesji.',
      sessionStateConnected: 'połączono',
      sessionStatePending: 'oczekiwanie',
      sessionOnlineYes: 'online',
      sessionOnlineNo: 'offline',
      stopServer: 'Zatrzymaj ADB Server',
      restartServer: 'Uruchom ponownie ADB Server',
      disconnectSession: 'Disconnect',
      reconnectSession: 'Reconnect',
      sessionSourceWizard: 'Kreator',
      sessionSourceDetected: 'Auto-wykryte',
      stopServerRequested: 'Wysłano żądanie zatrzymania ADB server.',
      restartServerRequested: 'Wysłano żądanie restartu ADB server.',
      disconnectSessionRequested: 'Sesja została rozłączona (oznaczona jako offline).',
      reconnectSessionRequested: 'Wysłano żądanie ponownego połączenia sesji.',
      quickReconnectTitle: 'Szybkie połączenie WiFi (IP:PORT)',
      quickReconnectHint: 'Użyj, gdy telefon zmienił port ADB po WiFi (bez wracania do kreatora).',
      quickReconnectButton: 'Połącz teraz',
      quickReconnectRequested: 'Wysłano szybkie połączenie WiFi.',
      browseConsole: 'Przeglądaj konsolę',
      consoleInactive: 'Konsola nieaktywna po zakończeniu setupu',
      consoleReadonly: 'Tryb tylko do odczytu',
      wizardReadonly: 'Informacje',
      wizardOverlayCompleted: 'Zakończono konfigurację',
      wizardLockedBySessions: 'Kreator zablokowany — rozłącz aktywne sesje',
      infoNoStatus: 'Brak dodatkowych informacji.',
      autoScroll: 'Auto Scroll',
      copyLog: 'Kopiuj log',
      clearLog: 'Wyczyść log',
      statusSelectedWifi: 'Wybrano WiFi.',
      statusMethodSelected: 'Wybrano metodę: {method}.',
      statusMethodKept: 'Bieżąca metoda parowania pozostaje: {method}.',
      statusManualAccepted: 'Dane ręczne parowania przyjęte.',
      statusConnectAccepted: 'Dane końcowego połączenia przyjęte. Finalizuję setup...',
      bootstrapError: 'Błąd bootstrap',
      socketError: 'Błąd socket',
      logSetupStarted: 'Rozpoczęto setup (timeout: {seconds}s).',
      logSetupStartedNoTimeout: 'Rozpoczęto setup.',
      logWaitingChoiceNoTimeout: 'Czekam na wybór transportu (USB/WiFi).',
      logManualPairingIncomplete: 'Niekompletne dane ręcznego parowania.',
      logInitializingSetup: 'Inicjalizacja setupu WiFi...',
      logWaitingForStatus: 'Oczekiwanie na status...',
      logStartupUiUnavailable: 'UI startowe nie jest dostępne. Przeglądarka może pokazać komunikat fallback z podpowiedzią ręcznego builda.',
      logManualPairingChosen: 'Wybrano ręczne parowanie. Czekam na IP/PORT/KOD.',
      logPairingEndpointDetected: 'Wykryto endpoint parowania: {endpoint}. Uruchamiam adb pair...',
      logQrPairingSuccess: 'Parowanie QR zakończone: {result}',
      logManualPairingSuccess: 'Parowanie ręczne zakończone: {result}',
      logDiscoverConnectEndpoint: 'Szukam endpointu _adb-tls-connect dla hosta {host} (retry do 15s)...',
      logSuggestedConnectEndpoint: 'Sugerowany endpoint connect: {endpoint}',
      logConnectEndpointNotFound: 'Nie udało się automatycznie wykryć endpointu connect. Wpisz ręcznie IP/PORT w kroku 4.',
      logStep4Prompt: 'Krok 4: Podaj końcowe IP/PORT połączenia i zatwierdź przyciskiem.',
      logAutoConnectEndpointDetected: 'Automatycznie wykryto endpoint connect. Finalizuję połączenie...',
      logWizardCompleted: 'Setup kreatora zakończony. Kontynuuję uruchamianie serwera MCP.',
      logManualPairingTimeout: 'Nie podano danych ręcznego parowania w czasie oczekiwania.',
      logConnectTimeout: 'Nie podano końcowego Connect IP/PORT w czasie setupu.',
      logUsbConnectPrompt: 'Krok 2 (USB): Podłącz telefon przewodem i kliknij przycisk Connect.',
      logUsbConnectTimeout: 'Nie potwierdzono kroku USB Connect w czasie setupu.',
      logUsbRunningCommands: 'Wykonuję komendy ADB dla połączenia USB...',
      logUsbConnectRequested: 'Żądanie USB connect wysłane z kreatora.',
      logUsbStartServer: 'USB: uruchamiam adb start-server.',
      logUsbSwitchTransport: 'USB: przełączam transport adb usb.',
      logUsbWaitingDevice: 'USB: czekam na urządzenie (adb wait-for-device)...',
      logUsbRetryStartServer: 'USB retry #{attempt}: uruchamiam adb start-server.',
      logUsbRetrySwitchTransport: 'USB retry #{attempt}: przełączam transport adb usb.',
      logUsbRetryWaitingDevice: 'USB retry #{attempt}: czekam na urządzenie (adb wait-for-device)...',
      logUsbAttemptRunCommands: 'Próba USB #{attempt}: Wykonuję komendy ADB dla połączenia USB...',
      logUsbAttemptStartServerFailed: 'Próba USB #{attempt}: ADB start-server failed: {error}. Popraw problem i kliknij Connect ponownie.',
      logUsbAttemptUsbFailed: 'Próba USB #{attempt}: ADB usb failed: {error}. Kliknij Connect ponownie.',
      logUsbAttemptWaitForDeviceFailed: 'Próba USB #{attempt}: USB wait-for-device failed: {error}. Kliknij Connect ponownie.',
      logUsbAttemptNoDevice: 'Próba USB #{attempt}: ADB nie wykrył aktywnego urządzenia USB po wait-for-device. Kliknij Connect ponownie.',
      logUsbReady: 'Połączenie USB gotowe: {device}.',
      logMdnsSubnetHint: 'Najczęstsza przyczyna: telefon i komputer są w innej podsieci WiFi (lub włączona jest izolacja klientów/AP isolation). Lokalne zakresy hosta: {ranges}. Upewnij się, że telefon jest w tym samym segmencie LAN.',
      lastPollNever: 'nigdy',
      secAgo: 's temu'
    },
    en: {
      title: 'Android UI MCP Server',
      language: 'Language',
      theme: 'Theme',
      pin: 'Pin',
      unpin: 'Unpin',
      appLogoAlt: 'Android UI MCP Server logo',
      qrImageAlt: 'ADB WiFi pairing QR code',
      light: 'Light',
      dark: 'Dark',
      wizard: 'Wizard',
      diagnostics: 'Diagnostics',
      socket: 'Socket',
      socketInactiveUsb: 'inactive (USB)',
      socketConnecting: 'connecting',
      socketConnected: 'connected',
      socketErrorState: 'error',
      socketInactive: 'inactive',
      levelInfo: 'INFO',
      levelWarn: 'WARN',
      levelError: 'ERROR',
      phaseInit: 'initialization',
      phaseWaitingChoice: 'waiting for choice',
      phaseWaitingPairingMethod: 'waiting for pairing method',
      phaseDiscoveringPairingEndpoint: 'discovering pairing endpoint',
      phasePairing: 'pairing',
      phaseDiscoveringConnectEndpoint: 'discovering connect endpoint',
      phaseWaitingConnectEndpoint: 'waiting for connect endpoint',
      phaseWaitingManualFallback: 'waiting for manual fallback',
      phaseCompleted: 'completed',
      phaseFinished: 'finished',
      phaseTimeout: 'timeout',
      phaseError: 'error',
      adbVersion: 'ADB',
      adbMissing: 'ADB missing in system',
      phase: 'Phase',
      time: 'Time',
      chooseTransport: 'Step 1: choose transport',
      usb: 'USB Cable',
      wifi: 'WiFi',
      choosePairing: 'Step 2 (WiFi): choose pairing method',
      usbConnectStep: 'Step 2 (USB): connect via ADB',
      usbConnectHint: 'Connect the phone with USB cable, accept USB debugging and click Connect.',
      usbConnectButton: 'Connect via USB',
      usbRetryBadge: 'Retry #{attempt}',
      qr: 'QR Code',
      manual: 'Manual',
      skipPairing: 'Skip (already paired)',
      qrStep: 'Step 3 (QR): scan the code',
      loadingQr: 'Loading QR code...',
      serviceName: 'Service name',
      manualStep: 'Step 3 (Manual): provide IP/PORT/CODE',
      pairingIpPlaceholder: 'e.g. 192.168.1.17',
      pairingPortPlaceholder: 'e.g. 39483',
      pairingCodePlaceholder: 'e.g. 466476',
      pairManual: 'Pair manually',
      connectStep: 'Step 4: final IP and PORT for connection',
      connectIpPlaceholder: 'e.g. 192.168.1.17',
      connectPortPlaceholder: 'e.g. 41103',
      submitConnect: 'Use connect values',
      connectLookupPending: 'Searching connect IP and PORT...',
      connectLookupFailedManual: 'Could not find IP and PORT automatically. Enter values manually.',
      finished: 'Setup finished successfully',
      activeSessions: 'Active Sessions',
      noActiveSessions: 'No active sessions.',
      sessionStateConnected: 'connected',
      sessionStatePending: 'pending',
      sessionOnlineYes: 'online',
      sessionOnlineNo: 'offline',
      stopServer: 'Stop ADB Server',
      restartServer: 'Restart ADB Server',
      stopServerRequested: 'ADB server stop request sent.',
      restartServerRequested: 'ADB server restart request sent.',
      sessionSourceWizard: 'Wizard',
      sessionSourceDetected: 'Auto-detected',
      disconnectSessionRequested: 'Session disconnected (marked offline).',
      reconnectSessionRequested: 'Session reconnect requested.',
      quickReconnectTitle: 'Quick WiFi connect (IP:PORT)',
      quickReconnectHint: 'Use this when phone changed ADB WiFi port (without going through wizard again).',
      quickReconnectButton: 'Connect now',
      quickReconnectRequested: 'Quick WiFi connect request sent.',
      wizardReadonly: 'Information',
      wizardLockedBySessions: 'Wizard locked — disconnect active sessions',
      infoNoStatus: 'No additional information.',
      autoScroll: 'Auto Scroll',
      copyLog: 'Copy Log',
      clearLog: 'Clear Log',
      on: 'ON',
      off: 'OFF',
      statusSelectedUsb: 'USB selected.',
      statusSelectedWifi: 'WiFi selected.',
      statusMethodSelected: 'Method selected: {method}.',
      statusMethodKept: 'Current pairing method remains: {method}.',
      statusManualAccepted: 'Manual pairing data accepted.',
      statusConnectAccepted: 'Final connection data accepted. Finalizing setup...',
      bootstrapError: 'Bootstrap error',
      socketError: 'Socket error',
      logSetupStarted: 'Setup started (timeout: {seconds}s).',
      logSetupStartedNoTimeout: 'Setup started.',
      logWaitingChoiceNoTimeout: 'Waiting for transport choice (USB/WiFi).',
      logManualPairingIncomplete: 'Incomplete manual pairing data.',
      logInitializingSetup: 'Initializing WiFi setup...',
      logWaitingForStatus: 'Waiting for status...',
      logStartupUiUnavailable: 'Startup UI is unavailable. Browser may show fallback message with manual build hint.',
      logManualPairingChosen: 'Manual pairing selected. Waiting for IP/PORT/CODE.',
      logPairingEndpointDetected: 'Pairing endpoint detected: {endpoint}. Starting adb pair...',
      logQrPairingSuccess: 'QR pairing successful: {result}',
      logManualPairingSuccess: 'Manual pairing successful: {result}',
      logDiscoverConnectEndpoint: 'Searching for _adb-tls-connect endpoint for host {host} (retry up to 15s)...',
      logSuggestedConnectEndpoint: 'Suggested connect endpoint: {endpoint}',
      logConnectEndpointNotFound: 'Could not auto-detect connect endpoint. Enter IP/PORT manually in step 4.',
      logStep4Prompt: 'Step 4: Provide final connection IP/PORT and confirm using the button.',
      logAutoConnectEndpointDetected: 'Connect endpoint detected automatically. Finalizing connection...',
      logWizardCompleted: 'Wizard setup completed. Continuing MCP server startup.',
      logManualPairingTimeout: 'Manual pairing data was not provided before timeout.',
      logConnectTimeout: 'Final connect IP/PORT was not provided during setup timeout.',
      logUsbConnectPrompt: 'Step 2 (USB): Connect your phone via cable and click Connect.',
      logUsbConnectTimeout: 'USB Connect step was not confirmed before timeout.',
      logUsbRunningCommands: 'Running ADB commands for USB connection...',
      logUsbConnectRequested: 'USB connect requested from wizard.',
      logUsbStartServer: 'USB: starting adb start-server.',
      logUsbSwitchTransport: 'USB: switching adb transport to usb.',
      logUsbWaitingDevice: 'USB: waiting for device (adb wait-for-device)...',
      logUsbRetryStartServer: 'USB retry #{attempt}: starting adb start-server.',
      logUsbRetrySwitchTransport: 'USB retry #{attempt}: switching adb transport to usb.',
      logUsbRetryWaitingDevice: 'USB retry #{attempt}: waiting for device (adb wait-for-device)...',
      logUsbAttemptRunCommands: 'USB attempt #{attempt}: running ADB commands for USB connection...',
      logUsbAttemptStartServerFailed: 'USB attempt #{attempt}: ADB start-server failed: {error}. Fix the issue and click Connect again.',
      logUsbAttemptUsbFailed: 'USB attempt #{attempt}: ADB usb failed: {error}. Click Connect again.',
      logUsbAttemptWaitForDeviceFailed: 'USB attempt #{attempt}: USB wait-for-device failed: {error}. Click Connect again.',
      logUsbAttemptNoDevice: 'USB attempt #{attempt}: ADB did not detect an active USB device after wait-for-device. Click Connect again.',
      logUsbReady: 'USB connection ready: {device}.',
      logMdnsSubnetHint: 'Most likely cause: the phone and computer are on different WiFi subnets (or client/AP isolation is enabled). Local host ranges: {ranges}. Make sure the phone is on the same LAN segment.',
    },
    de: {
      title: 'Android UI MCP Server',
      language: 'Sprache',
      theme: 'Design',
      pin: 'Anheften',
      unpin: 'Lösen',
      appLogoAlt: 'Android UI MCP Server Logo',
      qrImageAlt: 'ADB WiFi Pairing-QR-Code',
      light: 'Hell',
      dark: 'Dunkel',
      progress: 'Fortschritt',
      wizard: 'Assistent',
      diagnostics: 'Diagnose',
      socket: 'Socket',
      socketInactiveUsb: 'inaktiv (USB)',
      phase: 'Phase',
      time: 'Zeit',
      timeout: 'Timeout',
      lastPoll: 'Letzte Abfrage',
      chooseTransport: 'Schritt 1: Transport wählen',
      usb: 'USB-Kabel',
      wifi: 'WiFi',
      choosePairing: 'Schritt 2 (WiFi): Pairing-Methode wählen',
      qr: 'QR-Code',
      manual: 'Manuell',
      skipPairing: 'Überspringen (bereits gekoppelt)',
      qrStep: 'Schritt 3 (QR): Code scannen',
      loadingQr: 'QR-Code wird geladen...',
      serviceName: 'Dienstname',
      manualStep: 'Schritt 3 (Manuell): IP/PORT/CODE eingeben',
      pairingIpPlaceholder: 'z. B. 192.168.1.17',
      pairingPortPlaceholder: 'z. B. 39483',
      pairingCodePlaceholder: 'z. B. 466476',
      pairManual: 'Manuell koppeln',
      connectStep: 'Schritt 4: finale IP und PORT',
      connectIpPlaceholder: 'z. B. 192.168.1.17',
      connectPortPlaceholder: 'z. B. 41103',
      submitConnect: 'Connect-Werte verwenden',
      connectLookupPending: 'Suche nach Connect-IP und PORT...',
      connectLookupFailedManual: 'IP und PORT konnten nicht automatisch gefunden werden. Bitte manuell eingeben.',
      activeSessions: 'Aktive Sitzungen',
      wizardReadonly: 'Informationen',
      wizardOverlayCompleted: 'Konfiguration abgeschlossen',
      finished: 'Setup erfolgreich abgeschlossen',
      browseConsole: 'Konsole anzeigen',
      consoleInactive: 'Konsole nach Abschluss inaktiv',
      consoleReadonly: 'Nur-Lesen-Modus',
      autoScroll: 'Auto-Scroll',
      copyLog: 'Log kopieren',
      clearLog: 'Log leeren',
      off: 'AUS',
      statusSelectedUsb: 'USB ausgewählt.',
      statusSelectedWifi: 'WiFi ausgewählt.',
      statusMethodSelected: 'Methode gewählt: {method}.',
      statusManualAccepted: 'Manuelle Pairing-Daten übernommen.',
      statusConnectAccepted: 'Verbindungsdaten übernommen. Setup wird abgeschlossen...',
      bootstrapError: 'Bootstrap-Fehler',
      socketError: 'Socket-Fehler',
      logSetupStartedNoTimeout: 'Setup gestartet.',
      logWaitingChoiceNoTimeout: 'Warte auf Transportauswahl (USB/WiFi).',
      logManualPairingIncomplete: 'Unvollständige manuelle Pairing-Daten.',
      lastPollNever: 'nie',
      secAgo: 's her'
      ,
      stopServer: 'ADB-Server stoppen',
      restartServer: 'ADB-Server neu starten'
    },
    fr: {
      title: 'Android UI MCP Server',
      language: 'Langue',
      theme: 'Thème',
      pin: 'Épingler',
      unpin: 'Désépingler',
      appLogoAlt: 'Logo Android UI MCP Server',
      qrImageAlt: 'Code QR d’appairage ADB WiFi',
      light: 'Clair',
      dark: 'Sombre',
      progress: 'Progression',
      wizard: 'Assistant',
      diagnostics: 'Diagnostic',
      socket: 'Socket',
      socketInactiveUsb: 'inactif (USB)',
      phase: 'Phase',
      time: 'Temps',
      timeout: 'Timeout',
      lastPoll: 'Dernier poll',
      chooseTransport: 'Étape 1 : choisir le transport',
      usb: 'Câble USB',
      wifi: 'WiFi',
      choosePairing: 'Étape 2 (WiFi) : choisir la méthode de pairage',
      qr: 'Code QR',
      manual: 'Manuel',
      skipPairing: 'Ignorer (déjà appairé)',
      qrStep: 'Étape 3 (QR) : scanner le code',
      loadingQr: 'Chargement du code QR...',
      serviceName: 'Nom du service',
      manualStep: 'Étape 3 (Manuel) : saisir IP/PORT/CODE',
      pairingIpPlaceholder: 'ex. 192.168.1.17',
      pairingPortPlaceholder: 'ex. 39483',
      pairingCodePlaceholder: 'ex. 466476',
      pairManual: 'Appairage manuel',
      connectStep: 'Étape 4 : IP et PORT finaux',
      connectIpPlaceholder: 'ex. 192.168.1.17',
      connectPortPlaceholder: 'ex. 41103',
      submitConnect: 'Utiliser les valeurs connect',
      connectLookupPending: 'Recherche de l\'IP et du PORT connect...',
      connectLookupFailedManual: 'Impossible de trouver automatiquement l\'IP et le PORT. Saisissez-les manuellement.',
      activeSessions: 'Sessions actives',
      wizardReadonly: 'Informations',
      wizardOverlayCompleted: 'Configuration terminée',
      finished: 'Configuration terminée avec succès',
      browseConsole: 'Parcourir la console',
      consoleInactive: 'Console inactive après la configuration',
      consoleReadonly: 'Mode lecture seule',
      autoScroll: 'Défilement auto',
      copyLog: 'Copier le log',
      clearLog: 'Effacer le log',
      statusSelectedWifi: 'WiFi sélectionné.',
      statusMethodSelected: 'Méthode choisie : {method}.',
      statusManualAccepted: 'Données d’appairage manuel acceptées.',
      statusConnectAccepted: 'Données de connexion acceptées. Finalisation...',
      bootstrapError: 'Erreur bootstrap',
      socketError: 'Erreur socket',
      logSetupStartedNoTimeout: 'Setup démarré.',
      logWaitingChoiceNoTimeout: 'En attente du choix du transport (USB/WiFi).',
      logManualPairingIncomplete: 'Données d’appairage manuel incomplètes.',
      lastPollNever: 'jamais',
      secAgo: 's'
      ,
      stopServer: 'Arrêter le serveur ADB',
      restartServer: 'Redémarrer le serveur ADB'
    },
    es: {
      title: 'Android UI MCP Server',
      language: 'Idioma',
      theme: 'Tema',
      pin: 'Fijar',
      unpin: 'Desfijar',
      appLogoAlt: 'Logo de Android UI MCP Server',
      qrImageAlt: 'Código QR de emparejamiento ADB WiFi',
      light: 'Claro',
      dark: 'Oscuro',
      progress: 'Progreso',
      wizard: 'Asistente',
      diagnostics: 'Diagnóstico',
      socket: 'Socket',
      socketInactiveUsb: 'inactivo (USB)',
      phase: 'Fase',
      time: 'Tiempo',
      timeout: 'Timeout',
      lastPoll: 'Último poll',
      chooseTransport: 'Paso 1: elige transporte',
      usb: 'Cable USB',
      wifi: 'WiFi',
      choosePairing: 'Paso 2 (WiFi): elige método de emparejamiento',
      qr: 'Código QR',
      manual: 'Manual',
      skipPairing: 'Omitir (ya emparejado)',
      qrStep: 'Paso 3 (QR): escanea el código',
      loadingQr: 'Cargando código QR...',
      serviceName: 'Nombre del servicio',
      manualStep: 'Paso 3 (Manual): introduce IP/PORT/CODE',
      pairingIpPlaceholder: 'ej. 192.168.1.17',
      pairingPortPlaceholder: 'ej. 39483',
      pairingCodePlaceholder: 'ej. 466476',
      pairManual: 'Emparejar manualmente',
      connectStep: 'Paso 4: IP y PORT finales',
      connectIpPlaceholder: 'ej. 192.168.1.17',
      connectPortPlaceholder: 'ej. 41103',
      submitConnect: 'Usar valores connect',
      connectLookupPending: 'Buscando IP y PORT de connect...',
      connectLookupFailedManual: 'No se pudo encontrar IP y PORT automáticamente. Introdúcelos manualmente.',
      activeSessions: 'Sesiones activas',
      wizardReadonly: 'Información',
      wizardOverlayCompleted: 'Configuración completada',
      finished: 'Configuración finalizada correctamente',
      browseConsole: 'Explorar consola',
      consoleInactive: 'Consola inactiva al finalizar',
      consoleReadonly: 'Modo solo lectura',
      autoScroll: 'Auto Scroll',
      copyLog: 'Copiar log',
      clearLog: 'Borrar log',
      statusSelectedWifi: 'WiFi seleccionado.',
      statusMethodSelected: 'Método seleccionado: {method}.',
      statusManualAccepted: 'Datos manuales de emparejamiento aceptados.',
      statusConnectAccepted: 'Datos de conexión aceptados. Finalizando setup...',
      bootstrapError: 'Error de bootstrap',
      socketError: 'Error de socket',
      logSetupStartedNoTimeout: 'Configuración iniciada.',
      logWaitingChoiceNoTimeout: 'Esperando elección de transporte (USB/WiFi).',
      logManualPairingIncomplete: 'Datos de emparejamiento manual incompletos.',
      lastPollNever: 'nunca',
      secAgo: 's'
      ,
      stopServer: 'Detener servidor ADB',
      restartServer: 'Reiniciar servidor ADB'
    },
    pt: {
      title: 'Android UI MCP Server',
      language: 'Idioma',
      theme: 'Tema',
      pin: 'Fixar',
      unpin: 'Desafixar',
      appLogoAlt: 'Logo do Android UI MCP Server',
      qrImageAlt: 'Código QR de pareamento ADB WiFi',
      light: 'Claro',
      dark: 'Escuro',
      progress: 'Progresso',
      wizard: 'Assistente',
      diagnostics: 'Diagnóstico',
      socket: 'Socket',
      socketInactiveUsb: 'inativo (USB)',
      phase: 'Fase',
      time: 'Tempo',
      timeout: 'Timeout',
      lastPoll: 'Último poll',
      chooseTransport: 'Etapa 1: escolha o transporte',
      usb: 'Cabo USB',
      wifi: 'WiFi',
      choosePairing: 'Etapa 2 (WiFi): escolha o método de pareamento',
      qr: 'Código QR',
      manual: 'Manual',
      skipPairing: 'Pular (já pareado)',
      qrStep: 'Etapa 3 (QR): escaneie o código',
      loadingQr: 'Carregando código QR...',
      serviceName: 'Nome do serviço',
      manualStep: 'Etapa 3 (Manual): informe IP/PORT/CODE',
      pairingIpPlaceholder: 'ex.: 192.168.1.17',
      pairingPortPlaceholder: 'ex.: 39483',
      pairingCodePlaceholder: 'ex.: 466476',
      pairManual: 'Parear manualmente',
      connectStep: 'Etapa 4: IP e PORT finais',
      connectIpPlaceholder: 'ex.: 192.168.1.17',
      connectPortPlaceholder: 'ex.: 41103',
      submitConnect: 'Usar valores connect',
      connectLookupPending: 'Buscando IP e PORT de connect...',
      connectLookupFailedManual: 'Não foi possível encontrar IP e PORT automaticamente. Insira manualmente.',
      activeSessions: 'Sessões ativas',
      wizardReadonly: 'Informações',
      wizardOverlayCompleted: 'Configuração concluída',
      finished: 'Configuração concluída com sucesso',
      browseConsole: 'Navegar no console',
      consoleInactive: 'Console inativo após finalizar',
      consoleReadonly: 'Modo somente leitura',
      autoScroll: 'Rolagem auto',
      copyLog: 'Copiar log',
      clearLog: 'Limpar log',
      statusSelectedWifi: 'WiFi selecionado.',
      statusMethodSelected: 'Método selecionado: {method}.',
      statusManualAccepted: 'Dados manuais de pareamento aceitos.',
      statusConnectAccepted: 'Dados de conexão aceitos. Finalizando setup...',
      bootstrapError: 'Erro de bootstrap',
      socketError: 'Erro de socket',
      logSetupStartedNoTimeout: 'Setup iniciado.',
      logWaitingChoiceNoTimeout: 'Aguardando escolha do transporte (USB/WiFi).',
      logManualPairingIncomplete: 'Dados manuais de pareamento incompletos.',
      lastPollNever: 'nunca',
      secAgo: 's atrás'
      ,
      stopServer: 'Parar servidor ADB',
      restartServer: 'Reiniciar servidor ADB'
    },
    ru: {
      title: 'Android UI MCP Server',
      language: 'Язык',
      theme: 'Тема',
      pin: 'Закрепить',
      unpin: 'Открепить',
      appLogoAlt: 'Логотип Android UI MCP Server',
      qrImageAlt: 'QR-код сопряжения ADB WiFi',
      light: 'Светлая',
      dark: 'Тёмная',
      progress: 'Прогресс',
      wizard: 'Мастер',
      diagnostics: 'Диагностика',
      socket: 'Socket',
      socketInactiveUsb: 'неактивно (USB)',
      phase: 'Фаза',
      time: 'Время',
      timeout: 'Таймаут',
      lastPoll: 'Последний poll',
      chooseTransport: 'Шаг 1: выберите транспорт',
      usb: 'USB кабель',
      wifi: 'WiFi',
      choosePairing: 'Шаг 2 (WiFi): выберите метод сопряжения',
      qr: 'QR-код',
      manual: 'Вручную',
      skipPairing: 'Пропустить (уже сопряжено)',
      qrStep: 'Шаг 3 (QR): отсканируйте код',
      loadingQr: 'Загрузка QR-кода...',
      serviceName: 'Имя сервиса',
      manualStep: 'Шаг 3 (Вручную): введите IP/PORT/CODE',
      pairingIpPlaceholder: 'напр. 192.168.1.17',
      pairingPortPlaceholder: 'напр. 39483',
      pairingCodePlaceholder: 'напр. 466476',
      pairManual: 'Сопрячь вручную',
      connectStep: 'Шаг 4: финальные IP и PORT',
      connectIpPlaceholder: 'напр. 192.168.1.17',
      connectPortPlaceholder: 'напр. 41103',
      submitConnect: 'Использовать connect',
      connectLookupPending: 'Поиск IP и PORT для connect...',
      connectLookupFailedManual: 'Не удалось автоматически найти IP и PORT. Введите их вручную.',
      activeSessions: 'Активные сессии',
      wizardReadonly: 'Информация',
      wizardOverlayCompleted: 'Конфигурация завершена',
      finished: 'Настройка успешно завершена',
      browseConsole: 'Просмотреть консоль',
      consoleInactive: 'Консоль неактивна после завершения',
      consoleReadonly: 'Режим только чтения',
      autoScroll: 'Автопрокрутка',
      copyLog: 'Скопировать лог',
      clearLog: 'Очистить лог',
      off: 'OFF',
      statusSelectedUsb: 'Выбран USB.',
      statusSelectedWifi: 'Выбран WiFi.',
      statusMethodSelected: 'Выбран метод: {method}.',
      statusManualAccepted: 'Данные ручного сопряжения приняты.',
      statusConnectAccepted: 'Данные подключения приняты. Завершаю setup...',
      bootstrapError: 'Ошибка bootstrap',
      socketError: 'Ошибка socket',
      logSetupStartedNoTimeout: 'Настройка запущена.',
      logWaitingChoiceNoTimeout: 'Ожидание выбора транспорта (USB/WiFi).',
      logManualPairingIncomplete: 'Неполные данные ручного сопряжения.',
      lastPollNever: 'никогда',
      secAgo: 'с назад'
      ,
      stopServer: 'Остановить сервер ADB',
      restartServer: 'Перезапустить сервер ADB'
    },
    zh: {
      title: 'Android UI MCP Server',
      language: '语言',
      theme: '主题',
      pin: '固定',
      unpin: '取消固定',
      appLogoAlt: 'Android UI MCP Server 标志',
      qrImageAlt: 'ADB WiFi 配对二维码',
      light: '浅色',
      dark: '深色',
      progress: '进度',
      wizard: '向导',
      diagnostics: '诊断',
      socket: 'Socket',
      socketInactiveUsb: '未激活（USB）',
      phase: '阶段',
      time: '时间',
      timeout: '超时',
      lastPoll: '最近轮询',
      chooseTransport: '步骤 1：选择连接方式',
      usb: 'USB 线',
      wifi: 'WiFi',
      choosePairing: '步骤 2（WiFi）：选择配对方式',
      qr: '二维码',
      manual: '手动',
      skipPairing: '跳过（已配对）',
      qrStep: '步骤 3（二维码）：扫码',
      loadingQr: '正在加载二维码...',
      serviceName: '服务名',
      manualStep: '步骤 3（手动）：输入 IP/PORT/CODE',
      pairingIpPlaceholder: '例如 192.168.1.17',
      pairingPortPlaceholder: '例如 39483',
      pairingCodePlaceholder: '例如 466476',
      pairManual: '手动配对',
      connectStep: '步骤 4：最终连接 IP 和 PORT',
      connectIpPlaceholder: '例如 192.168.1.17',
      connectPortPlaceholder: '例如 41103',
      submitConnect: '使用 connect 值',
      connectLookupPending: '正在查找 connect 的 IP 和 PORT...',
      connectLookupFailedManual: '无法自动找到 IP 和 PORT，请手动输入。',
      activeSessions: '活动会话',
      wizardReadonly: '信息',
      wizardOverlayCompleted: '配置已完成',
      finished: '设置已成功完成',
      browseConsole: '浏览控制台',
      consoleInactive: '设置完成后控制台已停用',
      consoleReadonly: '只读模式',
      autoScroll: '自动滚动',
      copyLog: '复制日志',
      clearLog: '清除日志',
      off: '关',
      statusSelectedUsb: '已选择 USB。',
      statusSelectedWifi: '已选择 WiFi。',
      statusMethodSelected: '已选择方式：{method}。',
      statusManualAccepted: '已接收手动配对数据。',
      statusConnectAccepted: '已接收连接数据，正在完成 setup...',
      bootstrapError: 'Bootstrap 错误',
      socketError: 'Socket 错误',
      logSetupStartedNoTimeout: '设置已开始。',
      logWaitingChoiceNoTimeout: '等待选择传输方式（USB/WiFi）。',
      logManualPairingIncomplete: '手动配对数据不完整。',
      lastPollNever: '从未',
      secAgo: '秒前'
      ,
      stopServer: '停止 ADB 服务器',
      restartServer: '重启 ADB 服务器'
    },
    ja: {
      title: 'Android UI MCP Server',
      language: '言語',
      theme: 'テーマ',
      pin: '固定',
      unpin: '固定解除',
      appLogoAlt: 'Android UI MCP Server ロゴ',
      qrImageAlt: 'ADB WiFi ペアリング QR コード',
      light: 'ライト',
      dark: 'ダーク',
      progress: '進捗',
      wizard: 'ウィザード',
      diagnostics: '診断',
      socket: 'Socket',
      socketInactiveUsb: '非アクティブ (USB)',
      phase: 'フェーズ',
      time: '時間',
      timeout: 'タイムアウト',
      lastPoll: '最終ポーリング',
      chooseTransport: 'ステップ1: 接続方法を選択',
      usb: 'USB ケーブル',
      wifi: 'WiFi',
      choosePairing: 'ステップ2 (WiFi): ペアリング方法を選択',
      qr: 'QRコード',
      manual: '手動',
      skipPairing: 'スキップ（既にペア済み）',
      qrStep: 'ステップ3 (QR): コードをスキャン',
      loadingQr: 'QRコードを読み込み中...',
      serviceName: 'サービス名',
      manualStep: 'ステップ3 (手動): IP/PORT/CODE を入力',
      pairingIpPlaceholder: '例: 192.168.1.17',
      pairingPortPlaceholder: '例: 39483',
      pairingCodePlaceholder: '例: 466476',
      pairManual: '手動でペアリング',
      connectStep: 'ステップ4: 最終 IP と PORT',
      connectIpPlaceholder: '例: 192.168.1.17',
      connectPortPlaceholder: '例: 41103',
      submitConnect: 'connect 値を使用',
      connectLookupPending: 'connect の IP と PORT を検索中...',
      connectLookupFailedManual: 'IP と PORT を自動検出できませんでした。手動で入力してください。',
      activeSessions: 'アクティブ セッション',
      wizardReadonly: '情報',
      wizardOverlayCompleted: '設定が完了しました',
      finished: 'セットアップが正常に完了しました',
      browseConsole: 'コンソールを閲覧',
      consoleInactive: 'セットアップ完了後、コンソールは非アクティブです',
      consoleReadonly: '読み取り専用モード',
      autoScroll: '自動スクロール',
      copyLog: 'ログをコピー',
      clearLog: 'ログをクリア',
      statusSelectedWifi: 'WiFi を選択しました。',
      statusMethodSelected: '方法を選択: {method}。',
      statusManualAccepted: '手動ペアリング情報を受信しました。',
      statusConnectAccepted: '接続情報を受信。セットアップを完了しています...',
      bootstrapError: 'Bootstrap エラー',
      socketError: 'Socket エラー',
      logSetupStartedNoTimeout: 'セットアップを開始しました。',
      logWaitingChoiceNoTimeout: '接続方式（USB/WiFi）の選択待ちです。',
      logManualPairingIncomplete: '手動ペアリング情報が不完全です。',
      lastPollNever: 'なし',
      secAgo: '秒前'
      ,
      stopServer: 'ADB サーバーを停止',
      restartServer: 'ADB サーバーを再起動'
    },
    ko: {
      title: 'Android UI MCP Server',
      language: '언어',
      theme: '테마',
      pin: '고정',
      unpin: '고정 해제',
      appLogoAlt: 'Android UI MCP Server 로고',
      qrImageAlt: 'ADB WiFi 페어링 QR 코드',
      light: '라이트',
      dark: '다크',
      progress: '진행률',
      wizard: '마법사',
      diagnostics: '진단',
      socket: 'Socket',
      socketInactiveUsb: '비활성 (USB)',
      phase: '단계',
      time: '시간',
      timeout: '타임아웃',
      lastPoll: '마지막 폴링',
      chooseTransport: '1단계: 전송 방식 선택',
      usb: 'USB 케이블',
      wifi: 'WiFi',
      choosePairing: '2단계(WiFi): 페어링 방식 선택',
      qr: 'QR 코드',
      manual: '수동',
      skipPairing: '건너뛰기(이미 페어링됨)',
      qrStep: '3단계(QR): 코드 스캔',
      loadingQr: 'QR 코드 로딩 중...',
      serviceName: '서비스 이름',
      manualStep: '3단계(수동): IP/PORT/CODE 입력',
      pairingIpPlaceholder: '예: 192.168.1.17',
      pairingPortPlaceholder: '예: 39483',
      pairingCodePlaceholder: '예: 466476',
      pairManual: '수동 페어링',
      connectStep: '4단계: 최종 IP/PORT',
      connectIpPlaceholder: '예: 192.168.1.17',
      connectPortPlaceholder: '예: 41103',
      submitConnect: 'connect 값 사용',
      connectLookupPending: 'connect IP와 PORT를 찾는 중...',
      connectLookupFailedManual: 'IP와 PORT를 자동으로 찾지 못했습니다. 수동으로 입력하세요.',
      activeSessions: '활성 세션',
      wizardReadonly: '정보',
      wizardOverlayCompleted: '구성이 완료되었습니다',
      finished: '설정이 성공적으로 완료되었습니다',
      browseConsole: '콘솔 보기',
      consoleInactive: '설정 완료 후 콘솔 비활성화',
      consoleReadonly: '읽기 전용 모드',
      autoScroll: '자동 스크롤',
      copyLog: '로그 복사',
      clearLog: '로그 지우기',
      statusSelectedWifi: 'WiFi 선택됨.',
      statusMethodSelected: '방법 선택: {method}.',
      statusManualAccepted: '수동 페어링 데이터가 적용되었습니다.',
      statusConnectAccepted: '연결 데이터 적용됨. 설정을 마무리 중...',
      bootstrapError: 'Bootstrap 오류',
      socketError: 'Socket 오류',
      logSetupStartedNoTimeout: '설정을 시작했습니다.',
      logWaitingChoiceNoTimeout: '전송 방식(USB/WiFi) 선택 대기 중입니다.',
      logManualPairingIncomplete: '수동 페어링 데이터가 불완전합니다.',
      lastPollNever: '없음',
      secAgo: '초 전'
      ,
      stopServer: 'ADB 서버 중지',
      restartServer: 'ADB 서버 다시 시작'
    },
    ar: {
      title: 'Android UI MCP Server',
      language: 'اللغة',
      theme: 'المظهر',
      pin: 'تثبيت',
      unpin: 'إلغاء التثبيت',
      appLogoAlt: 'شعار Android UI MCP Server',
      qrImageAlt: 'رمز QR لاقتران ADB WiFi',
      light: 'فاتح',
      dark: 'داكن',
      progress: 'التقدم',
      wizard: 'المعالج',
      diagnostics: 'التشخيص',
      socket: 'Socket',
      socketInactiveUsb: 'غير نشط (USB)',
      phase: 'المرحلة',
      time: 'الوقت',
      timeout: 'المهلة',
      lastPoll: 'آخر استطلاع',
      chooseTransport: 'الخطوة 1: اختر وسيلة الاتصال',
      usb: 'كابل USB',
      wifi: 'WiFi',
      choosePairing: 'الخطوة 2 (WiFi): اختر طريقة الاقتران',
      qr: 'رمز QR',
      manual: 'يدوي',
      skipPairing: 'تخطي (مقترن بالفعل)',
      qrStep: 'الخطوة 3 (QR): امسح الرمز',
      loadingQr: 'جارٍ تحميل رمز QR...',
      serviceName: 'اسم الخدمة',
      manualStep: 'الخطوة 3 (يدوي): أدخل IP/PORT/CODE',
      pairingIpPlaceholder: 'مثال: 192.168.1.17',
      pairingPortPlaceholder: 'مثال: 39483',
      pairingCodePlaceholder: 'مثال: 466476',
      pairManual: 'اقتران يدوي',
      connectStep: 'الخطوة 4: IP و PORT النهائيان',
      connectIpPlaceholder: 'مثال: 192.168.1.17',
      connectPortPlaceholder: 'مثال: 41103',
      submitConnect: 'استخدم قيم connect',
      connectLookupPending: 'جارٍ البحث عن IP وPORT للاتصال...',
      connectLookupFailedManual: 'تعذر العثور على IP وPORT تلقائياً. أدخلهما يدوياً.',
      activeSessions: 'الجلسات النشطة',
      wizardReadonly: 'معلومات',
      wizardOverlayCompleted: 'اكتملت التهيئة',
      finished: 'اكتمل الإعداد بنجاح',
      browseConsole: 'استعراض وحدة التحكم',
      consoleInactive: 'وحدة التحكم غير نشطة بعد إكمال الإعداد',
      consoleReadonly: 'وضع القراءة فقط',
      autoScroll: 'تمرير تلقائي',
      copyLog: 'نسخ السجل',
      clearLog: 'مسح السجل',
      off: 'إيقاف',
      statusSelectedUsb: 'تم اختيار USB.',
      statusSelectedWifi: 'تم اختيار WiFi.',
      statusMethodSelected: 'تم اختيار الطريقة: {method}.',
      statusManualAccepted: 'تم قبول بيانات الاقتران اليدوي.',
      statusConnectAccepted: 'تم قبول بيانات الاتصال. جاري إنهاء الإعداد...',
      bootstrapError: 'خطأ Bootstrap',
      socketError: 'خطأ Socket',
      logSetupStartedNoTimeout: 'تم بدء الإعداد.',
      logWaitingChoiceNoTimeout: 'بانتظار اختيار وسيلة الاتصال (USB/WiFi).',
      logManualPairingIncomplete: 'بيانات الاقتران اليدوي غير مكتملة.',
      lastPollNever: 'أبداً',
      secAgo: 'ث منذ'
      ,
      stopServer: 'إيقاف خادم ADB',
      restartServer: 'إعادة تشغيل خادم ADB'
    },
    hi: {
      title: 'Android UI MCP Server',
      language: 'भाषा',
      theme: 'थीम',
      pin: 'पिन करें',
      unpin: 'अनपिन करें',
      appLogoAlt: 'Android UI MCP Server लोगो',
      qrImageAlt: 'ADB WiFi पेयरिंग QR कोड',
      light: 'लाइट',
      dark: 'डार्क',
      progress: 'प्रगति',
      wizard: 'विज़ार्ड',
      diagnostics: 'डायग्नोस्टिक्स',
      socket: 'Socket',
      socketInactiveUsb: 'निष्क्रिय (USB)',
      phase: 'चरण',
      time: 'समय',
      timeout: 'टाइमआउट',
      lastPoll: 'आखिरी पोल',
      chooseTransport: 'स्टेप 1: ट्रांसपोर्ट चुनें',
      usb: 'USB केबल',
      wifi: 'WiFi',
      choosePairing: 'स्टेप 2 (WiFi): पेयरिंग मेथड चुनें',
      qr: 'QR कोड',
      manual: 'मैनुअल',
      skipPairing: 'स्किप करें (पहले से पेयर)',
      qrStep: 'स्टेप 3 (QR): कोड स्कैन करें',
      loadingQr: 'QR कोड लोड हो रहा है...',
      serviceName: 'सर्विस नाम',
      manualStep: 'स्टेप 3 (मैनुअल): IP/PORT/CODE भरें',
      pairingIpPlaceholder: 'उदा. 192.168.1.17',
      pairingPortPlaceholder: 'उदा. 39483',
      pairingCodePlaceholder: 'उदा. 466476',
      pairManual: 'मैनुअल पेयर करें',
      connectStep: 'स्टेप 4: अंतिम IP और PORT',
      connectIpPlaceholder: 'उदा. 192.168.1.17',
      connectPortPlaceholder: 'उदा. 41103',
      submitConnect: 'connect वैल्यू उपयोग करें',
      connectLookupPending: 'connect का IP और PORT खोजा जा रहा है...',
      connectLookupFailedManual: 'IP और PORT अपने आप नहीं मिले। कृपया मैन्युअली दर्ज करें।',
      activeSessions: 'सक्रिय सत्र',
      wizardReadonly: 'जानकारी',
      wizardOverlayCompleted: 'कॉन्फ़िगरेशन पूरा हुआ',
      finished: 'सेटअप सफलतापूर्वक पूरा हुआ',
      browseConsole: 'कंसोल देखें',
      consoleInactive: 'सेटअप पूरा होने के बाद कंसोल निष्क्रिय है',
      consoleReadonly: 'रीड-ओनली मोड',
      autoScroll: 'ऑटो स्क्रॉल',
      copyLog: 'लॉग कॉपी करें',
      clearLog: 'लॉग साफ करें',
      statusSelectedWifi: 'WiFi चुना गया।',
      statusMethodSelected: 'मेथड चुनी गई: {method}.',
      statusManualAccepted: 'मैनुअल पेयरिंग डेटा स्वीकार किया गया।',
      statusConnectAccepted: 'कनेक्शन डेटा स्वीकार। सेटअप पूरा किया जा रहा है...',
      bootstrapError: 'Bootstrap त्रुटि',
      socketError: 'Socket त्रुटि',
      logSetupStartedNoTimeout: 'सेटअप शुरू हो गया है।',
      logWaitingChoiceNoTimeout: 'ट्रांसपोर्ट चयन (USB/WiFi) की प्रतीक्षा है।',
      logManualPairingIncomplete: 'मैनुअल पेयरिंग डेटा अधूरा है।',
      lastPollNever: 'कभी नहीं',
      secAgo: 'सेकंड पहले'
      ,
      stopServer: 'ADB सर्वर रोकें',
      restartServer: 'ADB सर्वर पुनः चालू करें'
    }
  }), []);

  const localeOptions = useMemo(() => ([
    { value: 'pl', label: 'Polski' },
    { value: 'en', label: 'English' },
    { value: 'de', label: 'Deutsch' },
    { value: 'fr', label: 'Français' },
    { value: 'es', label: 'Español' },
    { value: 'pt', label: 'Português' },
    { value: 'ru', label: 'Русский' },
    { value: 'zh', label: '中文' },
    { value: 'ja', label: '日本語' },
    { value: 'ko', label: '한국어' },
    { value: 'ar', label: 'العربية' },
    { value: 'hi', label: 'हिन्दी' }
  ]), []);

  const detectLocale = () => {
    const supported = localeOptions.map((item) => item.value);
    const candidates = [...(navigator.languages || []), navigator.language].filter(Boolean);
    for (const candidate of candidates) {
      const normalized = String(candidate).toLowerCase();
      const shortCode = normalized.split('-')[0];
      if (supported.includes(shortCode)) {
        return shortCode;
      }
    }
    return 'en';
  };

  const detectTheme = (): ThemeMode => {
    if (window.matchMedia && window.matchMedia('(prefers-color-scheme: dark)').matches) {
      return 'dark';
    }
    return 'light';
  };

  const localizedBundles = useMemo(() => {
    const enBundle = I18N.en;
    return Object.fromEntries(
      Object.entries(I18N).map(([locale, bundle]) => [locale, { ...enBundle, ...bundle }])
    ) as Record<keyof typeof I18N, typeof I18N.en>;
  }, [I18N]);

  type TranslationKey = keyof typeof I18N.en;

  const t = (key: TranslationKey) => {
    const bundle = localizedBundles[activeLocale as keyof typeof localizedBundles] || localizedBundles.en;
    return bundle[key] || localizedBundles.en[key] || key;
  };

  useEffect(() => {
    if (!(import.meta as ImportMeta & { env?: { DEV?: boolean } }).env?.DEV) {
      return;
    }

    const englishKeys = Object.keys(I18N.en) as TranslationKey[];
    const missingByLocale = Object.entries(I18N)
      .map(([locale, bundle]) => ({
        locale,
        missing: englishKeys.filter((key) => !(key in bundle))
      }))
      .filter((entry) => entry.missing.length > 0);

    if (missingByLocale.length > 0) {
      console.warn('[i18n] Missing translation keys detected. Falling back to English.', missingByLocale);
    }
  }, [I18N]);

  const formatTemplate = (template: string, params: Record<string, string | number>) => {
    return template.replace(/\{(\w+)\}/g, (_match, key) => String(params[key] ?? ''));
  };

  const formatSessionDescription = (session: Snapshot['activeSessions'][number]) => {
    const parts = [
      session.state === 'connected' ? t('sessionStateConnected') : t('sessionStatePending'),
      session.online === false ? t('sessionOnlineNo') : t('sessionOnlineYes')
    ];

    const details = [session.serial?.trim(), session.endpoint?.trim()]
      .filter((value): value is string => Boolean(value))
      .filter((value, index, values) => values.findIndex((candidate) => candidate === value) === index);

    return [...parts, ...details].join(' • ');
  };

  const sessionActionLabels = useMemo(() => ({
    pl: { disconnect: 'Rozłącz', reconnect: 'Połącz ponownie' },
    en: { disconnect: 'Disconnect', reconnect: 'Reconnect' },
    de: { disconnect: 'Trennen', reconnect: 'Neu verbinden' },
    fr: { disconnect: 'Déconnecter', reconnect: 'Reconnecter' },
    es: { disconnect: 'Desconectar', reconnect: 'Reconectar' },
    pt: { disconnect: 'Desconectar', reconnect: 'Reconectar' },
    ru: { disconnect: 'Отключить', reconnect: 'Подключить снова' },
    zh: { disconnect: '断开连接', reconnect: '重新连接' },
    ja: { disconnect: '切断', reconnect: '再接続' },
    ko: { disconnect: '연결 해제', reconnect: '다시 연결' },
    ar: { disconnect: 'قطع الاتصال', reconnect: 'إعادة الاتصال' },
    hi: { disconnect: 'डिस्कनेक्ट', reconnect: 'रीकनेक्ट' }
  }), []);

  const actionLabels = sessionActionLabels[activeLocale as keyof typeof sessionActionLabels] || sessionActionLabels.en;

  const runtimeLabels = useMemo(() => ({
    pl: { aiAgents: 'Agenci', tools: 'Narzędzia', inUse: 'W użyciu', idle: 'Bezczynne', noAgents: 'Brak aktywnych agentów AI.', noTools: 'Brak narzędzi do wyświetlenia.', noDescription: 'Brak opisu.' },
    en: { aiAgents: 'AI Agents', tools: 'Tools', inUse: 'In use', idle: 'Idle', noAgents: 'No active AI agents.', noTools: 'No tools to display.', noDescription: 'No description available.' },
    de: { aiAgents: 'KI-Agenten', tools: 'Werkzeuge', inUse: 'In Verwendung', idle: 'Inaktiv', noAgents: 'Keine aktiven KI-Agenten.', noTools: 'Keine Werkzeuge zum Anzeigen.', noDescription: 'Keine Beschreibung verfügbar.' },
    fr: { aiAgents: 'Agents IA', tools: 'Outils', inUse: 'En cours d’utilisation', idle: 'Inactif', noAgents: 'Aucun agent IA actif.', noTools: 'Aucun outil à afficher.', noDescription: 'Aucune description disponible.' },
    es: { aiAgents: 'Agentes de IA', tools: 'Herramientas', inUse: 'En uso', idle: 'Inactivo', noAgents: 'No hay agentes de IA activos.', noTools: 'No hay herramientas para mostrar.', noDescription: 'No hay descripción disponible.' },
    pt: { aiAgents: 'Agentes de IA', tools: 'Ferramentas', inUse: 'Em uso', idle: 'Inativo', noAgents: 'Nenhum agente de IA ativo.', noTools: 'Nenhuma ferramenta para exibir.', noDescription: 'Sem descrição disponível.' },
    ru: { aiAgents: 'AI-агенты', tools: 'Инструменты', inUse: 'Используется', idle: 'Неактивно', noAgents: 'Нет активных AI-агентов.', noTools: 'Нет инструментов для отображения.', noDescription: 'Описание отсутствует.' },
    zh: { aiAgents: 'AI 代理', tools: '工具', inUse: '使用中', idle: '空闲', noAgents: '没有活动的 AI 代理。', noTools: '没有可显示的工具。', noDescription: '暂无描述。' },
    ja: { aiAgents: 'AI エージェント', tools: 'ツール', inUse: '使用中', idle: '待機中', noAgents: 'アクティブな AI エージェントはありません。', noTools: '表示するツールがありません。', noDescription: '説明はありません。' },
    ko: { aiAgents: 'AI 에이전트', tools: '도구', inUse: '사용 중', idle: '유휴', noAgents: '활성 AI 에이전트가 없습니다.', noTools: '표시할 도구가 없습니다.', noDescription: '설명이 없습니다.' },
    ar: { aiAgents: 'وكلاء الذكاء الاصطناعي', tools: 'الأدوات', inUse: 'قيد الاستخدام', idle: 'خامل', noAgents: 'لا توجد وكلاء ذكاء اصطناعي نشطون.', noTools: 'لا توجد أدوات للعرض.', noDescription: 'لا يوجد وصف.' },
    hi: { aiAgents: 'AI एजेंट', tools: 'उपकरण', inUse: 'उपयोग में', idle: 'निष्क्रिय', noAgents: 'कोई सक्रिय AI एजेंट नहीं है।', noTools: 'दिखाने के लिए कोई उपकरण नहीं।', noDescription: 'विवरण उपलब्ध नहीं है।' }
  }), []);

  const trRuntime = (key: keyof (typeof runtimeLabels)['en']) => {
    const bundle = runtimeLabels[activeLocale as keyof typeof runtimeLabels] || runtimeLabels.en;
    return bundle[key] || runtimeLabels.en[key] || key;
  };

  const isNativeLogMessage = (level: string, message: string) => {
    if (level === 'TERMINAL') return true;
    if (/^mDNS\s+DIAG:/i.test(message)) return false;
    return /(^|\s)(mdns|daemon|device\s+offline|emulator|list of devices attached|performing streamed install|success\b|failure\b)/i.test(message);
  };

  const translateUiLogMessage = (message: string): string => {
    const trimmed = message.trim();
    if (!trimmed) return trimmed;

    const phasePrefixMatch = trimmed.match(SETUP_PHASE_PREFIX_REGEX);
    if (phasePrefixMatch) {
      const phase = phasePrefixMatch[1];
      const translatedRest = translateUiLogMessage(phasePrefixMatch[2]);
      return `${phase}: ${translatedRest}`;
    }

    const setupStartedMatch = trimmed.match(/^(?:Rozpoczęto setup|Setup started) \(timeout:\s*(\d+)s\)\.$/i);
    if (setupStartedMatch) {
      return formatTemplate(t('logSetupStarted'), { seconds: setupStartedMatch[1] });
    }

    if (/^Rozpoczęto setup\.$/i.test(trimmed) || /^Setup started\.$/i.test(trimmed)) {
      return t('logSetupStartedNoTimeout');
    }

    if (/^Czekam na wybór transportu \(USB\/WiFi\)\.$/i.test(trimmed) || /^Waiting for transport choice \(USB\/WiFi\)\.$/i.test(trimmed)) {
      return t('logWaitingChoiceNoTimeout');
    }

    if (/^Niekompletne dane ręcznego parowania\.$/i.test(trimmed) || /^Incomplete manual pairing data\.$/i.test(trimmed)) {
      return t('logManualPairingIncomplete');
    }

    if (/^Inicjalizacja setupu WiFi\.\.\.$/i.test(trimmed) || /^Initializing WiFi setup\.\.\.$/i.test(trimmed)) {
      return t('logInitializingSetup');
    }

    if (/^Oczekiwanie na status\.\.\.$/i.test(trimmed) || /^Waiting for status\.\.\.$/i.test(trimmed)) {
      return t('logWaitingForStatus');
    }

    if (/^Startup UI build is unavailable\./i.test(trimmed) || /^UI startowe nie jest dostępne\./i.test(trimmed)) {
      return t('logStartupUiUnavailable');
    }

    if (/^Wybrano ręczne parowanie\./i.test(trimmed) || /^Manual pairing selected\./i.test(trimmed)) {
      return t('logManualPairingChosen');
    }

    const pairingEndpointMatch = trimmed.match(/^(?:Wykryto endpoint parowania|Pairing endpoint detected):\s*(.+?)\.\s*(?:Uruchamiam adb pair\.\.\.|Starting adb pair\.\.\.)$/i);
    if (pairingEndpointMatch) {
      return formatTemplate(t('logPairingEndpointDetected'), { endpoint: pairingEndpointMatch[1] });
    }

    const qrSuccessMatch = trimmed.match(/^(?:QR pairing successful|Parowanie QR zakończone):\s*(.*)$/i);
    if (qrSuccessMatch) {
      return formatTemplate(t('logQrPairingSuccess'), { result: qrSuccessMatch[1] || 'OK' });
    }

    const manualSuccessMatch = trimmed.match(/^(?:Manual pairing successful|Parowanie ręczne zakończone):\s*(.*)$/i);
    if (manualSuccessMatch) {
      return formatTemplate(t('logManualPairingSuccess'), { result: manualSuccessMatch[1] || 'OK' });
    }

    const discoverConnectMatch = trimmed.match(/^(?:Szukam endpointu _adb-tls-connect dla hosta|Searching for _adb-tls-connect endpoint for host)\s+(.+?)\s*\((?:retry do|retry up to)\s*15s\)\.\.\.$/i);
    if (discoverConnectMatch) {
      return formatTemplate(t('logDiscoverConnectEndpoint'), { host: discoverConnectMatch[1] });
    }

    const suggestedConnectMatch = trimmed.match(/^(?:Suggested connect endpoint|Sugerowany endpoint connect):\s*(.+)$/i);
    if (suggestedConnectMatch) {
      return formatTemplate(t('logSuggestedConnectEndpoint'), { endpoint: suggestedConnectMatch[1] });
    }

    if (/^Nie udało się automatycznie wykryć endpointu connect\./i.test(trimmed) || /^Could not auto-detect connect endpoint\./i.test(trimmed)) {
      return t('logConnectEndpointNotFound');
    }

    if (/^(?:Krok 4: Podaj końcowe IP\/PORT połączenia i zatwierdź przyciskiem\.|Step 4: Podaj końcowe IP\/PORT połączenia i zatwierdź przyciskiem\.|Step 4: Provide final connection IP\/PORT and confirm using the button\.)$/i.test(trimmed)) {
      return t('logStep4Prompt');
    }

    if (/^(?:Automatycznie wykryto endpoint connect\. Finalizuję połączenie\.\.\.|Connect endpoint detected automatically\. Finalizing connection\.\.\.)$/i.test(trimmed)) {
      return t('logAutoConnectEndpointDetected');
    }

    if (/^(?:Wizard setup completed\. Kontynuuję uruchamianie serwera MCP\.|Setup kreatora zakończony\. Kontynuuję uruchamianie serwera MCP\.|Wizard setup completed\. Continuing MCP server startup\.)$/i.test(trimmed)) {
      return t('logWizardCompleted');
    }

    if (/^Nie podano danych ręcznego parowania w czasie oczekiwania\./i.test(trimmed) || /^Manual pairing data was not provided before timeout\./i.test(trimmed)) {
      return t('logManualPairingTimeout');
    }

    if (/^Nie podano końcowego Connect IP\/PORT w czasie setupu\./i.test(trimmed) || /^Final connect IP\/PORT was not provided during setup timeout\./i.test(trimmed)) {
      return t('logConnectTimeout');
    }

    if (/^Krok 2 \(USB\): Podłącz telefon przewodem i kliknij przycisk Connect\.$/i.test(trimmed) || /^Step 2 \(USB\): Connect your phone via cable and click Connect\.$/i.test(trimmed)) {
      return t('logUsbConnectPrompt');
    }

    if (/^Nie potwierdzono kroku USB Connect w czasie setupu\./i.test(trimmed) || /^USB Connect step was not confirmed before timeout\./i.test(trimmed)) {
      return t('logUsbConnectTimeout');
    }

    if (/^Wykonuję komendy ADB dla połączenia USB\.\.\.$/i.test(trimmed) || /^Running ADB commands for USB connection\.\.\.$/i.test(trimmed)) {
      return t('logUsbRunningCommands');
    }

    if (/^USB connect requested from wizard\.$/i.test(trimmed)) {
      return t('logUsbConnectRequested');
    }

    if (/^USB: uruchamiam adb start-server\.$/i.test(trimmed) || /^USB: starting adb start-server\.$/i.test(trimmed)) {
      return t('logUsbStartServer');
    }

    if (/^USB: przełączam transport adb usb\.$/i.test(trimmed) || /^USB: switching adb transport to usb\.$/i.test(trimmed)) {
      return t('logUsbSwitchTransport');
    }

    if (/^USB: czekam na urządzenie \(adb wait-for-device\)\.\.\.$/i.test(trimmed) || /^USB: waiting for device \(adb wait-for-device\)\.\.\.$/i.test(trimmed)) {
      return t('logUsbWaitingDevice');
    }

    const usbRetryStartServerMatch = trimmed.match(/^USB retry #(\d+):\s*(?:uruchamiam adb start-server\.|starting adb start-server\.)$/i);
    if (usbRetryStartServerMatch) {
      return formatTemplate(t('logUsbRetryStartServer'), { attempt: usbRetryStartServerMatch[1] });
    }

    const usbRetrySwitchTransportMatch = trimmed.match(/^USB retry #(\d+):\s*(?:przełączam transport adb usb\.|switching adb transport to usb\.)$/i);
    if (usbRetrySwitchTransportMatch) {
      return formatTemplate(t('logUsbRetrySwitchTransport'), { attempt: usbRetrySwitchTransportMatch[1] });
    }

    const usbRetryWaitingDeviceMatch = trimmed.match(/^USB retry #(\d+):\s*(?:czekam na urządzenie \(adb wait-for-device\)\.\.\.|waiting for device \(adb wait-for-device\)\.\.\.)$/i);
    if (usbRetryWaitingDeviceMatch) {
      return formatTemplate(t('logUsbRetryWaitingDevice'), { attempt: usbRetryWaitingDeviceMatch[1] });
    }

    const usbAttemptRunMatch = trimmed.match(/^(?:Próba USB|USB attempt) #(\d+):\s*(?:Wykonuję komendy ADB dla połączenia USB\.\.\.|running ADB commands for USB connection\.\.\.)$/i);
    if (usbAttemptRunMatch) {
      return formatTemplate(t('logUsbAttemptRunCommands'), { attempt: usbAttemptRunMatch[1] });
    }

    const usbAttemptStartServerFailedMatch = trimmed.match(/^(?:Próba USB|USB attempt) #(\d+):\s*ADB start-server failed:\s*(.+?)\.\s*(?:Popraw problem i kliknij Connect ponownie\.|Fix the issue and click Connect again\.)$/i);
    if (usbAttemptStartServerFailedMatch) {
      return formatTemplate(t('logUsbAttemptStartServerFailed'), { attempt: usbAttemptStartServerFailedMatch[1], error: usbAttemptStartServerFailedMatch[2] });
    }

    const usbAttemptUsbFailedMatch = trimmed.match(/^(?:Próba USB|USB attempt) #(\d+):\s*ADB usb failed:\s*(.+?)\.\s*(?:Kliknij Connect ponownie\.|Click Connect again\.)$/i);
    if (usbAttemptUsbFailedMatch) {
      return formatTemplate(t('logUsbAttemptUsbFailed'), { attempt: usbAttemptUsbFailedMatch[1], error: usbAttemptUsbFailedMatch[2] });
    }

    const usbAttemptWaitForDeviceFailedMatch = trimmed.match(/^(?:Próba USB|USB attempt) #(\d+):\s*USB wait-for-device failed:\s*(.+?)\.\s*(?:Kliknij Connect ponownie\.|Click Connect again\.)$/i);
    if (usbAttemptWaitForDeviceFailedMatch) {
      return formatTemplate(t('logUsbAttemptWaitForDeviceFailed'), { attempt: usbAttemptWaitForDeviceFailedMatch[1], error: usbAttemptWaitForDeviceFailedMatch[2] });
    }

    const usbAttemptNoDeviceMatch = trimmed.match(/^(?:Próba USB|USB attempt) #(\d+):\s*(?:ADB nie wykrył aktywnego urządzenia USB po wait-for-device\. Kliknij Connect ponownie\.|ADB did not detect an active USB device after wait-for-device\. Click Connect again\.)$/i);
    if (usbAttemptNoDeviceMatch) {
      return formatTemplate(t('logUsbAttemptNoDevice'), { attempt: usbAttemptNoDeviceMatch[1] });
    }

    const usbReadyMatch = trimmed.match(/^(?:Połączenie USB gotowe|USB connection ready):\s*(.+?)\.?$/i);
    if (usbReadyMatch) {
      return formatTemplate(t('logUsbReady'), { device: usbReadyMatch[1] });
    }

    const mdnsSubnetHintMatch = trimmed.match(/^mDNS\s+DIAG:\s+Najczęstsza przyczyna to inna podsieć WiFi telefonu i komputera \(lub sieć gościnna\/AP isolation\)\. Host widzi lokalne zakresy:\s*(.+?)\.\s*Upewnij się, że telefon jest w tym samym segmencie LAN\.$/i);
    if (mdnsSubnetHintMatch) {
      return formatTemplate(t('logMdnsSubnetHint'), { ranges: mdnsSubnetHintMatch[1] });
    }

    return trimmed;
  };

  const antdTheme: ThemeConfig = useMemo(() => {
    if (themeMode === 'light') {
      return {
        token: {
          colorPrimary: '#16a34a',
          colorBgBase: '#f1f5f9',
          colorTextBase: '#0f172a',
          colorTextSecondary: '#334155',
          borderRadius: 10,
          fontSize: 15
        },
        components: {
          Card: { colorBgContainer: '#ffffff' },
          Input: { colorBgContainer: '#ffffff' },
          Select: { colorBgContainer: '#ffffff' },
          Progress: { defaultColor: '#16a34a', remainingColor: '#cbd5e1' }
        }
      };
    }

    return {
      token: {
        colorPrimary: '#22c55e',
        colorBgBase: '#0b1220',
        colorTextBase: '#e5e7eb',
        colorTextSecondary: '#cbd5e1',
        borderRadius: 10,
        fontSize: 15
      },
      components: {
        Card: { colorBgContainer: '#111827' },
        Input: { colorBgContainer: '#0b1220' },
        Select: { colorBgContainer: '#0b1220' },
        Progress: { defaultColor: '#22c55e', remainingColor: '#1f2937' }
      }
    };
  }, [themeMode]);

  const elapsedSec = Math.max(0, Math.round(snapshot.elapsedMs / 1000));

  useEffect(() => {
    setActiveLocale(detectLocale());
    setThemeMode(detectTheme());
  }, []);

  useEffect(() => {
    document.documentElement.setAttribute('data-theme', themeMode);
    document.documentElement.style.colorScheme = themeMode;
  }, [themeMode]);

  useEffect(() => {
    const root = document.documentElement;
    const topMetaElement = document.querySelector('.top-meta-card') as HTMLElement | null;

    const updateStickyHeight = () => {
      if (!topMetaElement) {
        root.style.setProperty('--top-meta-sticky-height', '0px');
        return;
      }

      const height = Math.ceil(topMetaElement.getBoundingClientRect().height);
      root.style.setProperty('--top-meta-sticky-height', `${isTopMetaPinned ? height : 0}px`);
    };

    updateStickyHeight();
    window.addEventListener('resize', updateStickyHeight);

    let resizeObserver: ResizeObserver | null = null;
    if (typeof ResizeObserver !== 'undefined' && topMetaElement) {
      resizeObserver = new ResizeObserver(updateStickyHeight);
      resizeObserver.observe(topMetaElement);
    }

    return () => {
      window.removeEventListener('resize', updateStickyHeight);
      resizeObserver?.disconnect();
    };
  }, [activeLocale, themeMode, showServerControls, isTopMetaPinned]);

  useEffect(() => {
    if (!isTopMetaPinned) {
      setIsTopMetaSticky(false);
      return;
    }

    const updateStickyState = () => {
      const topMetaElement = document.querySelector('.top-meta-card') as HTMLElement | null;
      if (!topMetaElement || window.matchMedia('(max-width: 640px)').matches) {
        setIsTopMetaSticky(false);
        return;
      }

      const top = topMetaElement.getBoundingClientRect().top;
      setIsTopMetaSticky(window.scrollY > 0 && top <= 0);
    };

    updateStickyState();
    window.addEventListener('scroll', updateStickyState, { passive: true });
    window.addEventListener('resize', updateStickyState);

    return () => {
      window.removeEventListener('scroll', updateStickyState);
      window.removeEventListener('resize', updateStickyState);
    };
  }, [isTopMetaPinned]);

  useEffect(() => {
    document.title = t('title');
  }, [activeLocale]);

  const { data: bootstrapData, error: bootstrapError } = useQuery({
    queryKey: ['startup-bootstrap'],
    queryFn: async () => {
      const response = await fetch('/bootstrap', { cache: 'no-store' });
      if (!response.ok) {
        throw new Error(`HTTP ${response.status}`);
      }
      return (await response.json()) as BootstrapPayload;
    },
    staleTime: Number.POSITIVE_INFINITY,
    gcTime: Number.POSITIVE_INFINITY,
    retry: false,
    refetchOnWindowFocus: false
  });

  useEffect(() => {
    if (!bootstrapData) return;
    setQrImage(bootstrapData.qrImageDataUrl);
    setServiceName(bootstrapData.serviceName);
    setAdbRuntime(bootstrapData.adb || null);
    setSnapshot(normalizeSnapshot(bootstrapData.diagnostics));
  }, [bootstrapData]);

  // When a secondary pairing cycle starts and QR discovery begins, re-fetch
  // bootstrap to pick up the newly generated QR code and service name.
  const prevQrPhaseRef = useRef(false);
  useEffect(() => {
    const inQrPhase = snapshot.phase === 'discovering-pairing-endpoint' && snapshot.pairingMethod === 'qr';
    if (!inQrPhase) {
      prevQrPhaseRef.current = false;
      return;
    }
    if (prevQrPhaseRef.current) return; // already refreshed for this QR phase entry
    prevQrPhaseRef.current = true;

    void (async () => {
      try {
        const response = await fetch('/bootstrap', { cache: 'no-store' });
        if (!response.ok) return;
        const data = (await response.json()) as { qrImageDataUrl?: string; serviceName?: string };
        if (data.qrImageDataUrl) setQrImage(data.qrImageDataUrl);
        if (data.serviceName) setServiceName(data.serviceName);
      } catch {
        // best-effort refresh — ignore errors
      }
    })();
  }, [snapshot.phase, snapshot.pairingMethod]);

  useEffect(() => {
    if (!bootstrapError) return;
    const message = bootstrapError instanceof Error ? bootstrapError.message : String(bootstrapError);
    setManualStatus(`${t('bootstrapError')}: ${message}`);
  }, [bootstrapError]);

  // Keep the socketStateRef in sync so the ping-snapshot merge can read the
  // current socket state without it being a reactive dependency.
  useEffect(() => {
    socketStateRef.current = socketState;
  }, [socketState]);

  // Tick for countdown timers in Tool Details
  useEffect(() => {
    const interval = setInterval(() => setNowMs(Date.now()), 250);
    return () => clearInterval(interval);
  }, []);

  useEffect(() => {
    const socket: Socket = io({ path: '/socket.io', transports: ['websocket'], reconnection: false });
    socketRef.current = socket;

    socket.on('connect', () => {
      setSocketState('connected');
    });

    socket.on('connect_error', (error) => {
      if (transportRef.current === 'usb') {
        setSocketState('inactive');
        return;
      }
      setSocketState('error');
      setManualStatus(`${t('socketError')}: ${error.message}`);
    });

    socket.on('disconnect', () => {
      if (transportRef.current === 'usb') {
        setSocketState('inactive');
      }
    });

    socket.on('diagnostic-snapshot', (next: Snapshot) => {
      setSnapshot(normalizeSnapshot(next));
    });

    socket.on('diagnostic-log', (payload: { line?: string }) => {
      if (!payload?.line) return;
      setSnapshot((prev) => {
        const logs = [...prev.logs, payload.line!].slice(-1000);
        return { ...prev, logs };
      });
    });

    return () => {
      socket.disconnect();
    };
  }, []);

  const { data: pingSnapshot } = useQuery({
    queryKey: ['startup-status-ping'],
    queryFn: async () => {
      const response = await fetch('/status', { cache: 'no-store' });
      if (!response.ok) {
        throw new Error(`HTTP ${response.status}`);
      }
      return (await response.json()) as Snapshot;
    },
    refetchInterval: 2000,
    refetchIntervalInBackground: true,
    retry: 1
  });

  useEffect(() => {
    if (!pingSnapshot) return;

    setSnapshot((prev) => {
      const mergedLogs = Array.isArray(pingSnapshot.logs) ? pingSnapshot.logs : prev.logs;
      // When socket is connected, trust socket.io for live tool activity state.
      // The HTTP poll snapshot may be stale (taken before the current tool started)
      // and would incorrectly override active invocations reported by socket events.
      const preserveRealtimeState = socketStateRef.current === 'connected';
      return normalizeSnapshot({
        ...prev,
        ...pingSnapshot,
        ...(preserveRealtimeState ? {
          activeTools: prev.activeTools,
          aiAgents: prev.aiAgents,
          toolProgress: prev.toolProgress
        } : {}),
        logs: mergedLogs.slice(-1000)
      });
    });
  }, [pingSnapshot]);

  useEffect(() => {
    const suggestedAddress = snapshot.suggestedConnectAddress?.trim();
    if (!suggestedAddress) return;

    const [ip, port] = suggestedAddress.split(':');
    if (ip) {
      setConnectIp((prev) => prev || ip);
    }
    if (port) {
      setConnectPort((prev) => prev || port);
    }
  }, [snapshot.suggestedConnectAddress]);

  useEffect(() => {
    if (snapshot.transport !== 'wifi') return;
    if (snapshot.phase !== 'waiting-connect-endpoint') return;

    const suggestedAddress = snapshot.suggestedConnectAddress?.trim();
    if (!suggestedAddress || !suggestedAddress.includes(':')) return;

    const [ip, port] = suggestedAddress.split(':');
    if (!ip || !port) return;

    const endpointKey = `${ip}:${port}`;
    if (autoSubmittedConnectEndpointRef.current === endpointKey) return;

    autoSubmittedConnectEndpointRef.current = endpointKey;

    setConnectIp((prev) => prev || ip);
    setConnectPort((prev) => prev || port);

    void (async () => {
      try {
        const response = await fetch('/wizard/connect', {
          method: 'POST',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify({ connectIp: ip, connectPort: port })
        });

        const data = (await response.json()) as { success?: boolean; error?: string };
        if (!response.ok || !data.success) {
          throw new Error(data.error || `Request failed: ${response.status}`);
        }

        setManualStatus(t('statusConnectAccepted'));
      } catch (error) {
        autoSubmittedConnectEndpointRef.current = null;
        setManualStatus(String(error));
      }
    })();
  }, [snapshot.transport, snapshot.phase, snapshot.suggestedConnectAddress, t]);

  useEffect(() => {
    const firstWifiSession = snapshot.activeSessions.find((session) => session.transport === 'wifi');
    const endpoint = firstWifiSession?.endpoint || firstWifiSession?.serial;
    if (!endpoint || !endpoint.includes(':')) return;

    const [ip, port] = endpoint.split(':');
    if (ip) {
      setQuickConnectIp((prev) => prev || ip);
    }
    if (port) {
      setQuickConnectPort((prev) => prev || port);
    }
  }, [snapshot.activeSessions]);

  useEffect(() => {
    transportRef.current = snapshot.transport;
  }, [snapshot.transport]);

  const connectedWizardSessionKey = useMemo(() => (
    snapshot.activeSessions
      .filter((session) => session.source === 'wizard' && session.state === 'connected' && session.online !== false)
      .map((session) => getSessionDedupKey(session))
      .sort()
      .join('|')
  ), [snapshot.activeSessions]);

  useEffect(() => {
    const shouldAutoResetWizard = Boolean(connectedWizardSessionKey)
      && (snapshot.phase === 'completed' || snapshot.phase === 'finished');

    if (!shouldAutoResetWizard) {
      return;
    }

    if (wizardAutoResetSessionRef.current === connectedWizardSessionKey) {
      return;
    }

    wizardAutoResetSessionRef.current = connectedWizardSessionKey;
    setSetupCompletedBannerVisible(true);
    setManualStatus('');
    setPairingIp('');
    setPairingPort('');
    setPairingCode('');
    setConnectIp('');
    setConnectPort('');
    autoSubmittedConnectEndpointRef.current = null;

    void (async () => {
      try {
        const response = await fetch('/wizard/reset', {
          method: 'POST',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify({})
        });

        const data = await response.json() as { success?: boolean; error?: string };
        if (!response.ok || !data.success) {
          throw new Error(data.error || `Request failed: ${response.status}`);
        }
      } catch (error) {
        wizardAutoResetSessionRef.current = null;
        setManualStatus(String(error));
      }
    })();
  }, [connectedWizardSessionKey, snapshot.phase]);

  const progressRatio = useMemo(() => {
    if (snapshot.transport === 'usb') {
      return snapshot.phase === 'completed' || snapshot.phase === 'finished' ? 100 : 50;
    }

    if (snapshot.transport !== 'wifi') return 0;

    if (!snapshot.pairingMethod) return 30;

    if (snapshot.phase === 'waiting-connect-endpoint') return 75;
    if (snapshot.phase === 'completed' || snapshot.phase === 'finished') return 100;
    if (snapshot.phase === 'pairing' || snapshot.phase === 'discovering-connect-endpoint') return 60;

    return 45;
  }, [snapshot.transport, snapshot.pairingMethod, snapshot.phase]);

  const currentStepIndex = Math.max(1, Math.round((progressRatio / 100) * 4));
  const localizedStatusMessage = useMemo(() => translateUiLogMessage(snapshot.statusMessage), [snapshot.statusMessage, activeLocale]);

  const parsedLogs = useMemo(() => {
    const regex = /^\[(?<iso>[^\]]+)\]\s+\[(?<level>[A-Z]+)\]\s*(?<message>.*)$/;
    return snapshot.logs.map((line, index) => {
      const match = line.match(regex);
      const iso = match?.groups?.iso || '';
      const level = (match?.groups?.level || 'INFO').toUpperCase();
      const message = match?.groups?.message || line;

      const timestamp = iso ? new Date(iso) : new Date();
      const validDate = !Number.isNaN(timestamp.getTime());
      const localizedTime = validDate
        ? timestamp.toLocaleTimeString(activeLocale, {
            hour: '2-digit',
            minute: '2-digit',
            second: '2-digit'
          })
        : '--:--:--';

      const localizedDate = validDate
        ? timestamp.toLocaleDateString(activeLocale, {
            year: 'numeric',
            month: '2-digit',
            day: '2-digit'
          })
        : '--/--/----';

      const translatedMessage = isNativeLogMessage(level, message)
        ? message
        : translateUiLogMessage(message);

      const terminalSeverityMatch = level === 'TERMINAL'
        ? message.match(/^\[(INFO|WARN|WARNING|ERROR|FATAL)\]/i)
        : null;

      const terminalSeverity = terminalSeverityMatch
        ? terminalSeverityMatch[1].toUpperCase().replace('WARNING', 'WARN')
        : null;

      return {
        id: `${index}-${line.length}`,
        level,
        terminalSeverity,
        message: translatedMessage,
        localizedDate,
        localizedTime,
        raw: line
      };
    });
  }, [snapshot.logs, activeLocale]);

  const toolCollapseItems = useMemo(() => (
    snapshot.activeTools.map((tool) => {
      const hasResult = !!tool.lastResult && Object.keys(tool.lastResult).length > 0;
      const hasLastRequestArgs = !!tool.lastRequestArgs && Object.keys(tool.lastRequestArgs).length > 0;
      const hasHistory = Array.isArray(tool.invocationHistory) && tool.invocationHistory.length > 0;

      const jsonPreStyle: React.CSSProperties = {
        marginTop: 4,
        padding: 8,
        background: 'rgba(0,0,0,0.25)',
        borderRadius: 4,
        fontSize: 11,
        overflowX: 'auto',
        whiteSpace: 'pre-wrap',
        wordBreak: 'break-all'
      };

      const lastResultNode = (hasLastRequestArgs || hasResult) ? (() => {
        const result = tool.lastResult as Record<string, unknown> | undefined;
        // Detect screenshot result: has a top-level base64 string
        const base64 = typeof result?.base64 === 'string' ? result.base64
          : typeof (result?.result as Record<string, unknown> | undefined)?.base64 === 'string'
            ? (result!.result as Record<string, unknown>).base64 as string
            : null;
        return (
          <div style={{ marginTop: 8 }}>
            <Typography.Text type="secondary" style={{ fontSize: 11, textTransform: 'uppercase', letterSpacing: 1 }}>
              Ostatnie wywołanie
            </Typography.Text>
            {hasLastRequestArgs && (
              <div style={{ marginTop: 4 }}>
                <Typography.Text type="secondary" style={{ fontSize: 10, textTransform: 'uppercase', letterSpacing: 1, opacity: 0.7 }}>
                  Request
                </Typography.Text>
                <pre style={jsonPreStyle}>{JSON.stringify(tool.lastRequestArgs, null, 2)}</pre>
              </div>
            )}
            {hasResult && (
              <div style={{ marginTop: hasLastRequestArgs ? 8 : 4 }}>
                <Typography.Text type="secondary" style={{ fontSize: 10, textTransform: 'uppercase', letterSpacing: 1, opacity: 0.7 }}>
                  Response
                </Typography.Text>
                {base64 ? (
                  <div style={{ marginTop: 4 }}>
                    <img
                      src={`data:image/png;base64,${base64}`}
                      alt="screenshot"
                      style={{ maxWidth: '100%', borderRadius: 4, border: '1px solid rgba(255,255,255,0.1)' }}
                    />
                  </div>
                ) : (
                  <pre style={jsonPreStyle}>{JSON.stringify(result, null, 2)}</pre>
                )}
              </div>
            )}
          </div>
        );
      })() : null;

      const historyNode = hasHistory ? (
        <div style={{ marginTop: 8 }}>
          <Typography.Text type="secondary" style={{ fontSize: 11, textTransform: 'uppercase', letterSpacing: 1 }}>
            Historia wywołań
          </Typography.Text>
          <Collapse
            size="small"
            style={{ marginTop: 4 }}
            items={(tool.invocationHistory ?? []).map((record) => ({
              key: record.invocationId,
              label: (
                <div style={{ display: 'flex', alignItems: 'center', gap: 6 }}>
                  <Tag color={record.success ? 'green' : 'red'} style={{ margin: 0, fontSize: 10 }}>
                    {record.success ? 'OK' : 'ERR'}
                  </Tag>
                  <Typography.Text style={{ fontSize: 11 }}>
                    {new Date(record.startedAt).toLocaleTimeString()}
                  </Typography.Text>
                  <Typography.Text type="secondary" style={{ fontSize: 11 }}>
                    {record.elapsedMs}ms
                  </Typography.Text>
                  {record.agentLabel && (
                    <Typography.Text type="secondary" style={{ fontSize: 11, marginLeft: 'auto' }}>
                      {record.agentLabel}
                    </Typography.Text>
                  )}
                </div>
              ),
              children: (() => {
                const hasReqArgs = !!record.requestArgs && Object.keys(record.requestArgs).length > 0;
                const hasRes = !!record.result && Object.keys(record.result).length > 0;
                const histItemStyle: React.CSSProperties = {
                  margin: 0,
                  padding: 6,
                  background: 'rgba(0,0,0,0.25)',
                  borderRadius: 4,
                  fontSize: 11,
                  overflowX: 'auto',
                  whiteSpace: 'pre-wrap',
                  wordBreak: 'break-all'
                };
                if (!hasReqArgs && !hasRes) {
                  return <Typography.Text type="secondary" style={{ fontSize: 11 }}>Brak danych.</Typography.Text>;
                }
                return (
                  <div>
                    {hasReqArgs && (
                      <div>
                        <Typography.Text type="secondary" style={{ fontSize: 10, textTransform: 'uppercase', letterSpacing: 1, opacity: 0.7 }}>Request</Typography.Text>
                        <pre style={histItemStyle}>{JSON.stringify(record.requestArgs, null, 2)}</pre>
                      </div>
                    )}
                    {hasRes && (
                      <div style={{ marginTop: hasReqArgs ? 8 : 0 }}>
                        <Typography.Text type="secondary" style={{ fontSize: 10, textTransform: 'uppercase', letterSpacing: 1, opacity: 0.7 }}>Response</Typography.Text>
                        <pre style={histItemStyle}>{JSON.stringify(record.result, null, 2)}</pre>
                      </div>
                    )}
                  </div>
                );
              })()
            }))}
          />
        </div>
      ) : null;

      return {
        key: tool.name,
        label: (
          <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', width: '100%' }}>
            <Typography.Text code>{tool.name}</Typography.Text>
            <div style={{ display: 'flex', alignItems: 'center', gap: 6, marginRight: 10 }}>
              {tool.activeInvocations > 0 && <Tag color="blue">x{tool.activeInvocations}</Tag>}
              <Tag color={tool.inUse ? 'green' : 'default'}>{tool.inUse ? trRuntime('inUse') : trRuntime('idle')}</Tag>
            </div>
          </div>
        ),
        children: (
          <div>
            {toolMdCache[tool.name] !== undefined ? (
              toolMdCache[tool.name] ? (
                <div className="tool-md-description">
                  <ReactMarkdown remarkPlugins={[remarkGfm]}>
                    {toolMdCache[tool.name] as string}
                  </ReactMarkdown>
                </div>
              ) : (
                <Typography.Paragraph style={{ marginBottom: 0 }}>
                  {localizeToolDescription(activeLocale, tool.name, tool.description || '', trRuntime('noDescription'))}
                </Typography.Paragraph>
              )
            ) : (
              <Typography.Paragraph style={{ marginBottom: 0 }}>
                {localizeToolDescription(activeLocale, tool.name, tool.description || '', trRuntime('noDescription'))}
              </Typography.Paragraph>
            )}
            {lastResultNode}
            {historyNode}
          </div>
        )
      };
    })
  ), [snapshot.activeTools, activeLocale, toolMdCache]);

  const toolCollapseActiveKeys = expandedToolKeys;

  useEffect(() => {
    setExpandedToolKeys((prev) => prev.filter((key) => snapshot.activeTools.some((tool) => tool.name === key)));
  }, [snapshot.activeTools]);

  // Clear MD cache when locale changes so descriptions are re-fetched in the new language
  const prevLocaleRef = useRef(activeLocale);
  useEffect(() => {
    if (prevLocaleRef.current !== activeLocale) {
      prevLocaleRef.current = activeLocale;
      setToolMdCache({});
    }
  }, [activeLocale]);

  // Fetch MD documentation for expanded tools that are not yet cached
  useEffect(() => {
    const toolsToFetch = expandedToolKeys.filter((key) => toolMdCache[key] === undefined);
    if (toolsToFetch.length === 0) return;
    // Mark as in-flight immediately to avoid duplicate requests
    setToolMdCache((prev) => {
      const patch: Record<string, string | null> = {};
      for (const key of toolsToFetch) {
        if (prev[key] === undefined) patch[key] = null; // null = loading/unknown
      }
      return { ...prev, ...patch };
    });
    for (const toolName of toolsToFetch) {
      fetch(`/tools/${encodeURIComponent(toolName)}/docs?locale=${encodeURIComponent(activeLocale)}`)
        .then((r) => (r.ok ? r.text() : null))
        .then((content) => {
          setToolMdCache((prev) => ({ ...prev, [toolName]: content }));
        })
        .catch(() => {
          setToolMdCache((prev) => ({ ...prev, [toolName]: null }));
        });
    }
  // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [expandedToolKeys, toolMdCache, activeLocale]);

  const postJson = async <T = { success?: boolean; error?: string }>(url: string, payload: unknown): Promise<T> => {
    const response = await fetch(url, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(payload)
    });
    const data = (await response.json()) as { success?: boolean; error?: string };
    if (!response.ok || !data.success) {
      throw new Error(data.error || `Request failed: ${response.status}`);
    }
    return data as T;
  };

  const onSelectTransport = async (transport: 'usb' | 'wifi') => {
    setSetupCompletedBannerVisible(false);
    setSnapshot((prev) => ({ ...prev, transport }));
    transportRef.current = transport;
    try {
      await postJson('/wizard/transport', { transport });
      setManualStatus(transport === 'usb' ? t('statusSelectedUsb') : t('statusSelectedWifi'));
    } catch (error) {
      setManualStatus(String(error));
    }
  };

  const onSelectPairingMethod = async (method: 'qr' | 'manual') => {
    try {
      const response = await postJson<{ success?: boolean; pairingMethod?: PairingMethodChoice; accepted?: boolean; message?: string }>('/wizard/pairing-method', { method });
      const effectiveMethod = response.pairingMethod ?? method;

      setSnapshot((prev) => ({
        ...prev,
        pairingMethod: effectiveMethod,
        transport: 'wifi'
      }));

      if (response.accepted === false) {
        setManualStatus(response.message || t('statusMethodKept').replace('{method}', effectiveMethod.toUpperCase()));
        return;
      }

      setManualStatus(t('statusMethodSelected').replace('{method}', effectiveMethod.toUpperCase()));
    } catch (error) {
      setManualStatus(String(error));
    }
  };

  const onSubmitManualPair = async () => {
    try {
      await postJson('/wizard/manual-pair', {
        pairingIp,
        pairingPort,
        pairingCode
      });
      setManualStatus(t('statusManualAccepted'));
    } catch (error) {
      setManualStatus(String(error));
    }
  };

  const onSubmitConnect = async () => {
    try {
      await postJson('/wizard/connect', {
        connectIp,
        connectPort
      });
      setManualStatus(t('statusConnectAccepted'));
    } catch (error) {
      setManualStatus(String(error));
    }
  };

  const onSubmitUsbConnect = async () => {
    try {
      await postJson('/wizard/usb-connect', {});
      setManualStatus(t('logUsbConnectRequested'));
    } catch (error) {
      setManualStatus(String(error));
    }
  };

  const onStopServer = async () => {
    try {
      await postJson('/control/stop', {});
      setManualStatus(t('stopServerRequested'));
    } catch (error) {
      setManualStatus(String(error));
    }
  };

  const onRestartServer = async () => {
    try {
      await postJson('/control/restart', {});
      setManualStatus(t('restartServerRequested'));
    } catch (error) {
      setManualStatus(String(error));
    }
  };

  const onClearLog = async () => {
    try {
      await postJson('/control/log/clear', {});
      setSnapshot((prev) => ({ ...prev, logs: [] }));
    } catch {
      setSnapshot((prev) => ({ ...prev, logs: [] }));
    }
  };

  const onDisconnectSession = async (sessionId: string) => {
    const actionKey = `disconnect:${sessionId}`;
    setSessionActionInFlight(actionKey);
    try {
      await postJson('/control/session/disconnect', { id: sessionId });
      const removedSession = snapshot.activeSessions.find((session) => session.id === sessionId);
      const removedSessionKey = removedSession ? getSessionDedupKey(removedSession) : null;
      setSnapshot((prev) => ({
        ...prev,
        activeSessions: prev.activeSessions.filter((session) => {
          if (session.id === sessionId) return false;
          if (removedSessionKey) {
            return getSessionDedupKey(session) !== removedSessionKey;
          }
          return true;
        })
      }));
      setManualStatus(t('disconnectSessionRequested'));
    } catch (error) {
      setManualStatus(String(error));
    } finally {
      setSessionActionInFlight(null);
    }
  };

  const onReconnectSession = async (sessionId: string) => {
    const actionKey = `reconnect:${sessionId}`;
    setSessionActionInFlight(actionKey);
    try {
      await postJson('/control/session/reconnect', { id: sessionId });
      setSnapshot((prev) => ({
        ...prev,
        activeSessions: prev.activeSessions.map((session) => (
          session.id === sessionId
            ? { ...session, state: 'connected', online: true }
            : session
        ))
      }));
      setManualStatus(t('reconnectSessionRequested'));
    } catch (error) {
      setManualStatus(String(error));
    } finally {
      setSessionActionInFlight(null);
    }
  };

  const onQuickReconnectEndpoint = async () => {
    const actionKey = 'quick-reconnect-endpoint';
    setSessionActionInFlight(actionKey);
    try {
      await postJson('/control/session/reconnect-endpoint', {
        connectIp: quickConnectIp,
        connectPort: quickConnectPort
      });
      setManualStatus(t('quickReconnectRequested'));
    } catch (error) {
      setManualStatus(String(error));
    } finally {
      setSessionActionInFlight(null);
    }
  };

  const scrollConsoleToBottom = () => {
    const scrollElement = consoleSimpleBarRef.current?.getScrollElement?.();
    if (!scrollElement) return;
    scrollElement.scrollTop = scrollElement.scrollHeight;
  };

  const onConsoleScroll = (event: Event) => {
    const target = event.target as HTMLElement | null;
    if (!target) return;
    const distanceFromBottom = target.scrollHeight - target.scrollTop - target.clientHeight;
    const atBottom = distanceFromBottom <= 8;
    setAutoScrollEnabled(atBottom);
  };

  useEffect(() => {
    if (!autoScrollEnabled) return;
    scrollConsoleToBottom();
  }, [autoScrollEnabled, parsedLogs]);

  const levelColor = (level: string) => {
    if (level === 'ERROR' || level === 'FATAL') return 'error';
    if (level === 'WARN' || level === 'WARNING') return 'warning';
    return 'processing';
  };

  const logBadgeColor = (level: string) => {
    if (level === 'ERROR' || level === 'FATAL') return 'red';
    if (level === 'WARN' || level === 'WARNING') return 'orange';
    if (level === 'TERMINAL') return 'cyan';
    return 'blue';
  };

  const severityBadgeColor = (severity: string) => {
    if (severity === 'ERROR' || severity === 'FATAL') return 'red';
    if (severity === 'WARN' || severity === 'WARNING') return 'orange';
    return 'geekblue';
  };

  const socketDisplay = socketState === 'inactive' && snapshot.transport === 'usb'
    ? t('socketInactiveUsb')
    : socketState === 'connecting'
      ? t('socketConnecting')
      : socketState === 'connected'
        ? t('socketConnected')
        : socketState === 'error'
          ? t('socketErrorState')
          : t('socketInactive');

  const statusLevelDisplay = snapshot.statusLevel === 'error'
    ? t('levelError')
    : snapshot.statusLevel === 'warn'
      ? t('levelWarn')
      : t('levelInfo');

  const phaseDisplay = (
    {
      init: t('phaseInit'),
      'waiting-choice': t('phaseWaitingChoice'),
      'waiting-pairing-method': t('phaseWaitingPairingMethod'),
      'discovering-pairing-endpoint': t('phaseDiscoveringPairingEndpoint'),
      pairing: t('phasePairing'),
      'discovering-connect-endpoint': t('phaseDiscoveringConnectEndpoint'),
      'waiting-connect-endpoint': t('phaseWaitingConnectEndpoint'),
      'waiting-manual-fallback': t('phaseWaitingManualFallback'),
      completed: t('phaseCompleted'),
      finished: t('phaseFinished'),
      timeout: t('phaseTimeout'),
      error: t('phaseError')
    } as Record<SetupPhase, string>
  )[snapshot.phase];

  const adbVersionShort = useMemo(() => {
    const full = adbRuntime?.version || '';
    const versionMatch = full.match(/(\d+\.\d+\.\d+)/);
    return versionMatch ? versionMatch[1] : full;
  }, [adbRuntime?.version]);

  const adbWidgetTitle = adbRuntime?.installed
    ? `${t('adbVersion')}: ${adbRuntime?.version || 'ok'}`
    : `${t('adbVersion')}: ${adbRuntime?.message || t('adbMissing')}`;

  const adbWidgetText = adbRuntime?.installed
    ? `${t('adbVersion')}: ${adbRuntime?.version || (adbVersionShort ? `ADB server protocol version: ${adbVersionShort}` : 'ok')}`
    : `${t('adbVersion')}: ${adbRuntime?.message || t('adbMissing')}`;

  const usbAttemptNumber = useMemo(() => {
    const fromStatus = snapshot.statusMessage.match(/(?:Próba USB|USB attempt) #(\d+)/i);
    if (fromStatus) return Number(fromStatus[1]);

    for (let i = snapshot.logs.length - 1; i >= 0; i -= 1) {
      const match = snapshot.logs[i].match(/(?:Próba USB|USB retry|USB attempt) #(\d+)/i);
      if (match) return Number(match[1]);
    }

    return 0;
  }, [snapshot.statusMessage, snapshot.logs]);

  const usbRetryBadgeText = formatTemplate(t('usbRetryBadge'), { attempt: usbAttemptNumber || 1 });
  const hasSuggestedConnectAddress = Boolean(snapshot.suggestedConnectAddress?.trim());
  const isConnectDiscoveryStep = snapshot.transport === 'wifi'
    && Boolean(snapshot.pairingMethod)
    && (
      snapshot.phase === 'discovering-connect-endpoint'
      || snapshot.phase === 'waiting-connect-endpoint'
      || snapshot.phase === 'waiting-manual-fallback'
    );

  const connectEndpointAutoDiscoveryFailed = isConnectDiscoveryStep
    && !hasSuggestedConnectAddress
    && snapshot.showConnectStep;

  const showConnectDiscoveryLoading = isConnectDiscoveryStep
    && !hasSuggestedConnectAddress
    && !connectEndpointAutoDiscoveryFailed
    && (
      snapshot.phase === 'discovering-connect-endpoint'
      || snapshot.phase === 'waiting-connect-endpoint'
    );

  const clearConnectLookupInfoTimers = () => {
    if (connectLookupInfoHideTimeoutRef.current !== null) {
      window.clearTimeout(connectLookupInfoHideTimeoutRef.current);
      connectLookupInfoHideTimeoutRef.current = null;
    }

    if (connectLookupInfoFadeTimeoutRef.current !== null) {
      window.clearTimeout(connectLookupInfoFadeTimeoutRef.current);
      connectLookupInfoFadeTimeoutRef.current = null;
    }
  };

  useEffect(() => {
    return () => {
      clearConnectLookupInfoTimers();
    };
  }, []);

  useEffect(() => {
    if (showConnectDiscoveryLoading) {
      clearConnectLookupInfoTimers();

      if (!connectLookupInfoVisible) {
        setConnectLookupInfoVisible(true);
      }
      if (connectLookupInfoFadingOut) {
        setConnectLookupInfoFadingOut(false);
      }
      if (connectLookupInfoStartRef.current === null) {
        connectLookupInfoStartRef.current = Date.now();
      }
      return;
    }

    if (!connectLookupInfoVisible) {
      connectLookupInfoStartRef.current = null;
      if (connectLookupInfoFadingOut) {
        setConnectLookupInfoFadingOut(false);
      }
      return;
    }

    clearConnectLookupInfoTimers();
    const startedAt = connectLookupInfoStartRef.current ?? Date.now();
    const elapsedMs = Date.now() - startedAt;
    const waitMs = Math.max(0, CONNECT_LOOKUP_INFO_MIN_VISIBLE_MS - elapsedMs);

    connectLookupInfoHideTimeoutRef.current = window.setTimeout(() => {
      setConnectLookupInfoFadingOut(true);
      connectLookupInfoFadeTimeoutRef.current = window.setTimeout(() => {
        setConnectLookupInfoVisible(false);
        setConnectLookupInfoFadingOut(false);
        connectLookupInfoStartRef.current = null;
      }, CONNECT_LOOKUP_INFO_FADE_OUT_MS);
    }, waitMs);

    return () => {
      clearConnectLookupInfoTimers();
    };
  }, [showConnectDiscoveryLoading, connectLookupInfoVisible, connectLookupInfoFadingOut]);

  const showConnectDiscoveryWarning = connectEndpointAutoDiscoveryFailed && !connectLookupInfoVisible;
  const showConnectStep = snapshot.transport === 'wifi'
    && Boolean(snapshot.pairingMethod)
    && snapshot.showConnectStep;
  const wizardLocked = snapshot.activeSessions.some(
    (session) => session.online !== false
  );
  const pairingMethodSelectionDisabled = wizardLocked
    || snapshot.transport !== 'wifi'
    || !(
      snapshot.phase === 'waiting-pairing-method'
      || (snapshot.phase === 'discovering-pairing-endpoint' && snapshot.pairingMethod === 'qr')
    );
  const topMetaPinLabel = t((isTopMetaPinned ? 'unpin' : 'pin') as PinLabelKey);
  const diagnosticsPinLabel = t((isDiagnosticsPinned ? 'unpin' : 'pin') as PinLabelKey);

  return (
    <ConfigProvider theme={antdTheme}>
      <div className="page">
        <Card className="main-card" variant="borderless">
          <Card
            className={`section-card top-meta-card ${isTopMetaPinned ? 'is-pinned' : ''} ${isTopMetaSticky ? 'is-sticky' : ''}`.trim()}
            variant="borderless"
          >
            <Row justify="center" align="middle" gutter={[16, 12]}>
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
                  <Space size={10} className="top-control top-control-adb">
                    <span
                      className={`adb-version-widget ${adbRuntime?.installed ? 'ok' : 'missing'}`}
                      title={adbWidgetTitle}
                    >
                      {adbWidgetText}
                    </span>
                    {showServerControls && (
                      <>
                        <Divider type="vertical" className="header-separator" />
                        <Space className="header-server-controls" size={8}>
                          <Button className="adb-server-btn adb-stop-btn" danger onClick={onStopServer}>{t('stopServer')}</Button>
                          <Button className="adb-server-btn adb-restart-btn" type="primary" onClick={onRestartServer}>{t('restartServer')}</Button>
                        </Space>
                      </>
                    )}
                  </Space>

                  <Divider type="vertical" className="header-separator" />

                  <Space size={10} className="top-control top-control-language">
                    <Typography.Text type="secondary">{t('language')}</Typography.Text>
                    <Select
                      value={activeLocale}
                      onChange={setActiveLocale}
                      options={localeOptions}
                      style={{ minWidth: 170 }}
                      showSearch
                      optionFilterProp="label"
                    />
                  </Space>

                  <Divider type="vertical" className="header-separator" />

                  <Space size={10} className="top-control top-control-theme">
                    <Typography.Text type="secondary">{t('theme')}</Typography.Text>
                    <Select
                      value={themeMode}
                      onChange={(value) => setThemeMode(value as ThemeMode)}
                      options={[
                        { value: 'light', label: t('light') },
                        { value: 'dark', label: t('dark') }
                      ]}
                      style={{ minWidth: 120 }}
                    />
                  </Space>

                  <Divider type="vertical" className="header-separator" />

                  <Button
                    className={`pin-toggle-btn ${isTopMetaPinned ? 'is-pinned' : ''}`}
                    type="default"
                    icon={isTopMetaPinned ? <PushpinFilled /> : <PushpinOutlined />}
                    onClick={() => setIsTopMetaPinned((prev) => !prev)}
                    aria-label={topMetaPinLabel}
                    title={topMetaPinLabel}
                  >
                    {topMetaPinLabel}
                  </Button>
                </Space>
                </div>
              </Col>
            </Row>
          </Card>

          <Row gutter={[0, 0]}>
            <Col xs={24} lg={14} className="main-layout-col main-layout-col-left">
              <Card className="section-card stacked-section info-section" title={t('wizardReadonly')}>
                <Space direction="vertical" size={10} style={{ width: '100%' }}>
                  {manualStatus && (
                    <Alert
                      type={/error|błąd|erro|erreur|fehler|ошиб|错误|エラー|오류|त्रुटि|خطأ/i.test(manualStatus) ? 'error' : 'success'}
                      message={manualStatus}
                      showIcon
                    />
                  )}
                  {(setupCompletedBannerVisible || isFinished)
                    ? <Alert type="success" showIcon message={t('finished')} />
                    : !wizardLocked && !(hasTrackedSessions && snapshot.phase === 'waiting-choice') && (
                        <Typography.Text type="secondary">{localizedStatusMessage || t('infoNoStatus')}</Typography.Text>
                      )}
                </Space>
              </Card>

              <Card className="section-card stacked-section" title={t('activeSessions')}>
                <Space direction="vertical" size={10} style={{ width: '100%' }}>
                  {snapshot.activeSessions.length === 0 && (
                    <Typography.Text type="secondary">{t('noActiveSessions')}</Typography.Text>
                  )}
                  {snapshot.activeSessions.map((session) => {
                    const disconnectKey = `disconnect:${session.id}`;
                    const reconnectKey = `reconnect:${session.id}`;
                    const isWifi = session.transport === 'wifi';
                    const sourceLabel = session.source === 'detected'
                      ? t('sessionSourceDetected')
                      : session.source === 'wizard'
                        ? t('sessionSourceWizard')
                        : null;

                    return (
                      <Alert
                        key={session.id}
                        showIcon
                        type={session.online === false ? 'error' : (session.state === 'connected' ? 'success' : 'info')}
                        message={(
                          <Space size={8} wrap>
                            <Typography.Text strong>{session.label}</Typography.Text>
                            <Tag color={isWifi ? 'geekblue' : 'purple'}>{isWifi ? 'WiFi' : 'USB'}</Tag>
                            {sourceLabel && (
                              <Tag color={session.source === 'detected' ? 'cyan' : 'gold'}>{sourceLabel}</Tag>
                            )}
                          </Space>
                        )}
                        description={formatSessionDescription(session)}
                        action={(
                          <Space>
                            <Button
                              size="small"
                              danger
                              onClick={() => onDisconnectSession(session.id)}
                              loading={sessionActionInFlight === disconnectKey}
                              disabled={!isWifi || sessionActionInFlight !== null}
                            >
                              {actionLabels.disconnect}
                            </Button>
                            <Button
                              size="small"
                              type="primary"
                              onClick={() => onReconnectSession(session.id)}
                              loading={sessionActionInFlight === reconnectKey}
                              disabled={!isWifi || sessionActionInFlight !== null}
                            >
                              {actionLabels.reconnect}
                            </Button>
                          </Space>
                        )}
                      />
                    );
                  })}

                  {!hasTrackedSessions && (
                  <>
                  <Divider style={{ margin: '6px 0' }} />
                  <Typography.Text strong>{t('quickReconnectTitle')}</Typography.Text>
                  <Typography.Text type="secondary">{t('quickReconnectHint')}</Typography.Text>
                  <Row gutter={[10, 10]}>
                    <Col xs={24} md={12}>
                      <Input
                        value={quickConnectIp}
                        onChange={(event) => setQuickConnectIp(event.target.value)}
                        placeholder={t('connectIpPlaceholder')}
                      />
                    </Col>
                    <Col xs={24} md={12}>
                      <Input
                        value={quickConnectPort}
                        onChange={(event) => setQuickConnectPort(event.target.value)}
                        placeholder={t('connectPortPlaceholder')}
                      />
                    </Col>
                  </Row>
                  <Button
                    type="primary"
                    onClick={onQuickReconnectEndpoint}
                    loading={sessionActionInFlight === 'quick-reconnect-endpoint'}
                    disabled={sessionActionInFlight !== null}
                  >
                    {t('quickReconnectButton')}
                  </Button>
                  </>
                  )}
                </Space>
              </Card>

              <Card
                className="section-card stacked-section"
                title={(
                  <div className="wizard-title-row">
                    <Space>
                      <WifiOutlined className="section-title-icon section-title-icon-wizard" />
                      {t('wizard')}
                    </Space>
                    <div className="wizard-progress-wrap">
                      <Progress
                        type="circle"
                        percent={progressRatio}
                        size={38}
                        strokeColor="#22c55e"
                        format={(percent) => `${percent ?? 0}%`}
                      />
                    </div>
                  </div>
                )}
              >
                <div className={wizardLocked ? 'wizard-readonly-wrap' : ''}>
                  <SimpleBar style={{ maxHeight: '64vh' }} autoHide={false}>
                    <Space direction="vertical" size={20} style={{ width: '100%' }}>
                    <Steps
                      size="small"
                      current={Math.max(0, currentStepIndex - 1)}
                      items={[
                        { title: '' },
                        { title: '' },
                        { title: '' },
                        { title: '' }
                      ]}
                    />

                    <Card className="step-card" size="small">
                      <Typography.Title level={5}>{t('chooseTransport')}</Typography.Title>
                      <Radio.Group
                        className="choice-group"
                        optionType="button"
                        buttonStyle="solid"
                        disabled={wizardLocked}
                        value={snapshot.transport}
                        onChange={(event) => onSelectTransport(event.target.value as 'usb' | 'wifi')}
                        options={[
                          { label: t('usb'), value: 'usb' },
                          { label: t('wifi'), value: 'wifi' }
                        ]}
                      />
                    </Card>

                    {!wizardLocked && snapshot.transport === 'usb' && (
                      <Card className="step-card" size="small">
                        <Typography.Title level={5}>{t('usbConnectStep')}</Typography.Title>
                        <Typography.Paragraph type="secondary">
                          {t('usbConnectHint')}
                        </Typography.Paragraph>
                        <Space size={10} wrap>
                          <Button type="primary" className="connect-action-btn" onClick={onSubmitUsbConnect} disabled={wizardLocked}>{t('usbConnectButton')}</Button>
                          {usbAttemptNumber > 0 && (
                            <Tag color="purple">{usbRetryBadgeText}</Tag>
                          )}
                        </Space>
                      </Card>
                    )}

                    {!wizardLocked && snapshot.transport === 'wifi' && (
                      <Card className="step-card" size="small">
                        <Typography.Title level={5}>{t('choosePairing')}</Typography.Title>
                        <Radio.Group
                          className="choice-group"
                          optionType="button"
                          buttonStyle="solid"
                          disabled={pairingMethodSelectionDisabled}
                          value={snapshot.pairingMethod}
                          onChange={(event) => onSelectPairingMethod(event.target.value as 'qr' | 'manual')}
                          options={[
                            { label: t('qr'), value: 'qr' },
                            { label: t('manual'), value: 'manual' }
                          ]}
                        />
                      </Card>
                    )}

                    {!wizardLocked && snapshot.transport === 'wifi' && snapshot.pairingMethod === 'qr' && (
                      <Card className="step-card" size="small">
                        <Typography.Title level={5}>{t('qrStep')}</Typography.Title>
                        {qrImage
                          ? <img className="qr" src={qrImage} alt={t('qrImageAlt')} />
                          : <Alert type="info" showIcon message={t('loadingQr')} />}
                        <Typography.Paragraph style={{ marginTop: 12 }}>
                          {t('serviceName')}: <Typography.Text code>{serviceName || '-'}</Typography.Text>
                        </Typography.Paragraph>
                      </Card>
                    )}

                    {!wizardLocked && snapshot.transport === 'wifi' && snapshot.pairingMethod === 'manual' && (
                      <Card className="step-card" size="small">
                        <Typography.Title level={5}>{t('manualStep')}</Typography.Title>
                        <Row gutter={[10, 10]}>
                          <Col xs={24} md={12}>
                            <Input value={pairingIp} onChange={(e) => setPairingIp(e.target.value)} placeholder={t('pairingIpPlaceholder')} disabled={wizardLocked} />
                          </Col>
                          <Col xs={24} md={12}>
                            <Input value={pairingPort} onChange={(e) => setPairingPort(e.target.value)} placeholder={t('pairingPortPlaceholder')} disabled={wizardLocked} />
                          </Col>
                          <Col span={24}>
                            <Input value={pairingCode} onChange={(e) => setPairingCode(e.target.value)} placeholder={t('pairingCodePlaceholder')} disabled={wizardLocked} />
                          </Col>
                        </Row>
                        <Divider style={{ margin: '12px 0' }} />
                        <Button type="primary" onClick={onSubmitManualPair} disabled={wizardLocked}>{t('pairManual')}</Button>
                      </Card>
                    )}

                    {!wizardLocked && showConnectStep && (
                      <Card className="step-card" size="small">
                        <Typography.Title level={5}>{t('connectStep')}</Typography.Title>
                        {connectLookupInfoVisible && (
                          <Alert
                            style={{ marginBottom: 10 }}
                            className={`connect-lookup-info-alert${connectLookupInfoFadingOut ? ' is-fading-out' : ''}`}
                            type="info"
                            showIcon
                            icon={<Spin size="small" />}
                            message={t('connectLookupPending')}
                          />
                        )}
                        {showConnectDiscoveryWarning && (
                          <Alert
                            style={{ marginBottom: 10 }}
                            className="connect-lookup-warning-alert"
                            type="warning"
                            showIcon
                            message={t('connectLookupFailedManual')}
                          />
                        )}
                        <Row gutter={[10, 10]}>
                          <Col xs={24} md={12}>
                            <Input value={connectIp} onChange={(e) => setConnectIp(e.target.value)} placeholder={t('connectIpPlaceholder')} disabled={wizardLocked} />
                          </Col>
                          <Col xs={24} md={12}>
                            <Input value={connectPort} onChange={(e) => setConnectPort(e.target.value)} placeholder={t('connectPortPlaceholder')} disabled={wizardLocked} />
                          </Col>
                        </Row>
                        <Divider style={{ margin: '12px 0' }} />
                        <Button type="primary" className="connect-action-btn" onClick={onSubmitConnect} disabled={wizardLocked}>{t('submitConnect')}</Button>
                      </Card>
                    )}

                    </Space>
                  </SimpleBar>
                  {wizardLocked && (
                    <div className="wizard-readonly-overlay">
                      <Typography.Text>{t('wizardLockedBySessions')}</Typography.Text>
                    </div>
                  )}
                </div>
              </Card>

              <Card className="section-card stacked-section" title={trRuntime('aiAgents')}>
                <Space direction="vertical" size={10} style={{ width: '100%' }}>
                  {snapshot.aiAgents.length === 0 && (
                    <Typography.Text type="secondary">{trRuntime('noAgents')}</Typography.Text>
                  )}
                  {snapshot.aiAgents.map((agent) => (
                    <Alert
                      key={agent.id}
                      showIcon
                      type={agent.inUse ? 'success' : 'info'}
                      message={(
                        <Space size={8} wrap>
                          <Typography.Text strong>{agent.label}</Typography.Text>
                          <Tag color={agent.inUse ? 'green' : 'default'}>{agent.inUse ? trRuntime('inUse') : trRuntime('idle')}</Tag>
                          <Tag color="blue">x{agent.activeInvocations}</Tag>
                        </Space>
                      )}
                      description={(
                        <Space size={[6, 6]} wrap>
                          <Typography.Text code>{agent.id}</Typography.Text>
                          {agent.activeTools.map((toolName) => (
                            <Tag key={`${agent.id}:${toolName}`} color="geekblue">{toolName}</Tag>
                          ))}
                        </Space>
                      )}
                    />
                  ))}
                </Space>
              </Card>

              {snapshot.toolProgress && snapshot.toolProgress.length > 0 && (
                <Card className="section-card stacked-section" title="Tool Details">
                  <Space direction="vertical" size={12} style={{ width: '100%' }}>
                    {snapshot.toolProgress.map((entry) => {
                      const hasTransfer = entry.totalBytes > 0;
                      const isCompleted = entry.stage === 'completed';
                      const TOOL_PROGRESS_RETENTION_MS_UI = 15000;
                      const remainingMs = isCompleted && entry.completedAt
                        ? Math.max(0, (entry.completedAt + TOOL_PROGRESS_RETENTION_MS_UI) - nowMs)
                        : null;
                      const remainingSec = remainingMs !== null ? Math.ceil(remainingMs / 1000) : null;
                      const countdownPct = remainingMs !== null ? (remainingMs / TOOL_PROGRESS_RETENTION_MS_UI) * 100 : null;

                      const jsonStyle: React.CSSProperties = {
                        margin: '4px 0 0',
                        padding: 8,
                        background: 'rgba(0,0,0,0.25)',
                        borderRadius: 4,
                        fontSize: 11,
                        overflowX: 'auto',
                        whiteSpace: 'pre-wrap',
                        wordBreak: 'break-all'
                      };

                      const formatJson = (obj: Record<string, unknown>): string =>
                        JSON.stringify(obj, (_k, v) =>
                          typeof v === 'string' && v.length > 300 ? `[${v.length} chars]` : v
                        , 2);

                      return (
                        <div key={`${entry.invocationId}-${entry.toolName}`}>
                          <Space size={8} wrap style={{ marginBottom: hasTransfer ? 6 : 4 }}>
                            <Typography.Text code>{entry.toolName}</Typography.Text>
                            {isCompleted
                              ? <Tag color="green">Ran</Tag>
                              : <Tag color="processing" icon={<SyncOutlined spin />}>Running</Tag>}
                            {isCompleted && countdownPct !== null && (
                              <Progress
                                type="circle"
                                percent={countdownPct}
                                size={28}
                                format={() => <span style={{ fontSize: 9 }}>{remainingSec}</span>}
                                strokeColor="#f59e0b"
                                trailColor="rgba(200,200,200,0.15)"
                              />
                            )}
                          </Space>
                          {hasTransfer ? (
                            <div>
                              <Typography.Text type="secondary" style={{ fontSize: 12 }}>
                                {(entry.transferredBytes / 1048576).toFixed(2)} / {(entry.totalBytes / 1048576).toFixed(2)} MB
                              </Typography.Text>
                              <Progress
                                percent={Math.round((entry.transferredBytes / entry.totalBytes) * 100)}
                                size="small"
                                style={{ marginTop: 4 }}
                              />
                            </div>
                          ) : (
                            <div>
                              {entry.requestArgs && Object.keys(entry.requestArgs).length > 0 && (
                                <div>
                                  <Typography.Text type="secondary" style={{ fontSize: 11, textTransform: 'uppercase', letterSpacing: 1 }}>
                                    Request
                                  </Typography.Text>
                                  <pre style={jsonStyle}>{formatJson(entry.requestArgs)}</pre>
                                </div>
                              )}
                              {entry.responseResult && Object.keys(entry.responseResult).length > 0 && (
                                <div style={{ marginTop: entry.requestArgs && Object.keys(entry.requestArgs).length > 0 ? 8 : 0 }}>
                                  <Typography.Text type="secondary" style={{ fontSize: 11, textTransform: 'uppercase', letterSpacing: 1 }}>
                                    Response
                                  </Typography.Text>
                                  <pre style={jsonStyle}>{formatJson(entry.responseResult)}</pre>
                                </div>
                              )}
                            </div>
                          )}
                        </div>
                      );
                    })}
                  </Space>
                </Card>
              )}

              <Card className="section-card stacked-section" title={trRuntime('tools')}>
                <Space direction="vertical" size={10} style={{ width: '100%' }}>
                  {snapshot.activeTools.length === 0
                    ? <Typography.Text type="secondary">{trRuntime('noTools')}</Typography.Text>
                    : (
                      <Collapse
                        size="small"
                        items={toolCollapseItems}
                        activeKey={toolCollapseActiveKeys}
                        onChange={(keys) => {
                          const normalized = Array.isArray(keys) ? keys : [keys];
                          setExpandedToolKeys(normalized.map((key) => String(key)));
                        }}
                        expandIconPosition="end"
                      />
                    )}
                </Space>
              </Card>
            </Col>

            <Col xs={24} lg={10} className="main-layout-col main-layout-col-right">
              <Card
                className={`section-card diagnostics-section ${isDiagnosticsPinned ? 'is-sticky' : ''}`}
                title={(
                  <Space>
                    {isFinished
                      ? <CheckCircleFilled className="section-title-icon section-title-icon-success" />
                      : <SyncOutlined spin className="section-title-icon section-title-icon-sync" />}
                    {t('diagnostics')}
                  </Space>
                )}
                extra={(
                  <Button
                    className={`pin-toggle-btn ${isDiagnosticsPinned ? 'is-pinned' : ''}`}
                    type="default"
                    size="small"
                    icon={isDiagnosticsPinned ? <PushpinFilled /> : <PushpinOutlined />}
                    onClick={() => setIsDiagnosticsPinned((prev) => !prev)}
                    aria-label={diagnosticsPinLabel}
                    title={diagnosticsPinLabel}
                  >
                    {diagnosticsPinLabel}
                  </Button>
                )}
              >
                <Space direction="vertical" size={10} style={{ width: '100%' }}>
                  <Space wrap>
                    <Tag color={snapshot.statusLevel === 'error' ? 'red' : snapshot.statusLevel === 'warn' ? 'orange' : 'blue'}>
                      {statusLevelDisplay}
                    </Tag>
                    <Badge status={levelColor(socketState.toUpperCase()) as 'success' | 'processing' | 'error' | 'default' | 'warning'} text={`${t('socket')}: ${socketDisplay}`} />
                    {!wizardLocked && !(hasTrackedSessions && snapshot.phase === 'waiting-choice') && (
                      <Typography.Text type="secondary">{t('phase')}: {phaseDisplay}</Typography.Text>
                    )}
                  </Space>

                  <Typography.Text>{t('time')}: {elapsedSec}s</Typography.Text>
                  {!wizardLocked && !(hasTrackedSessions && snapshot.phase === 'waiting-choice') && (
                    <Typography.Text strong>{localizedStatusMessage}</Typography.Text>
                  )}

                  <Space style={{ width: '100%', justifyContent: 'space-between' }} wrap>
                    <Space size={8}>
                      <Typography.Text>{t('autoScroll')}</Typography.Text>
                      <Switch
                        size="small"
                        checked={autoScrollEnabled}
                        onChange={(checked) => {
                          setAutoScrollEnabled(checked);
                          if (checked) {
                            requestAnimationFrame(scrollConsoleToBottom);
                          }
                        }}
                        checkedChildren={t('on')}
                        unCheckedChildren={t('off')}
                      />
                    </Space>
                    <Space size={4}>
                      <Button
                        size="small"
                        icon={<CopyOutlined />}
                        onClick={() => {
                          const text = parsedLogs
                            .map((e) => `[${e.localizedDate} ${e.localizedTime}] [${e.level}] ${e.message || e.raw}`)
                            .join('\n');
                          void navigator.clipboard.writeText(text);
                        }}
                      >
                        {t('copyLog')}
                      </Button>
                      <Button
                        size="small"
                        danger
                        icon={<DeleteOutlined />}
                        onClick={onClearLog}
                      >
                        {t('clearLog')}
                      </Button>
                    </Space>
                  </Space>

                  <Divider className="diagnostics-separator" />

                  <SimpleBar
                    ref={consoleSimpleBarRef}
                    style={{ maxHeight: '52vh' }}
                    autoHide={false}
                    scrollableNodeProps={{ onScroll: onConsoleScroll }}
                  >
                    <div className="console-list">
                      {parsedLogs.map((entry) => (
                        <div key={entry.id} className="console-row">
                          <Space align="start" size={8} wrap>
                            <span className="console-timestamp" title={`${entry.localizedDate} ${entry.localizedTime}`}>
                              <span className="console-date">{entry.localizedDate}</span>
                              <span className="console-time">{entry.localizedTime}</span>
                            </span>
                            <Tag color={logBadgeColor(entry.level)}>
                              {entry.level}
                            </Tag>
                            {entry.terminalSeverity && (entry.terminalSeverity === 'WARN' || entry.terminalSeverity === 'ERROR' || entry.terminalSeverity === 'FATAL') && (
                              <Tag color={severityBadgeColor(entry.terminalSeverity)}>
                                {entry.terminalSeverity}
                              </Tag>
                            )}
                          </Space>
                          <Typography.Text code className="console-code">
                            {entry.message || entry.raw}
                          </Typography.Text>
                        </div>
                      ))}
                    </div>
                  </SimpleBar>
                </Space>
              </Card>
            </Col>
          </Row>
        </Card>
      </div>
    </ConfigProvider>
  );
}
