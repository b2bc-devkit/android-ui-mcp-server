import { useEffect, useMemo, useRef, useState } from 'react';
import {
  Alert,
  Badge,
  Button,
  Card,
  Col,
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
import type { ThemeConfig } from 'antd';
import SimpleBar from 'simplebar-react';
import type SimpleBarCore from 'simplebar-core';
import { io, Socket } from 'socket.io-client';
import appLogo from '../../assets/icons/android-ui-mcp-server-64.png';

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
type PairingMethodChoice = 'qr' | 'manual' | 'skip' | null;
type ThemeMode = 'light' | 'dark';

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
  transport: TransportChoice;
  pairingMethod: PairingMethodChoice;
  suggestedConnectAddress?: string;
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
  timeoutMs: 180000,
  logs: ['[INFO] Oczekiwanie na status...'],
  highlightConnectManual: false,
  transport: null,
  pairingMethod: null
};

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
  const [consoleUnlocked, setConsoleUnlocked] = useState(false);
  const [autoScrollEnabled, setAutoScrollEnabled] = useState(true);
  const [connectLookupInfoVisible, setConnectLookupInfoVisible] = useState(false);
  const [connectLookupInfoFadingOut, setConnectLookupInfoFadingOut] = useState(false);
  const socketRef = useRef<Socket | null>(null);
  const transportRef = useRef<TransportChoice>(null);
  const consoleSimpleBarRef = useRef<SimpleBarCore | null>(null);
  const connectLookupInfoStartRef = useRef<number | null>(null);
  const connectLookupInfoHideTimeoutRef = useRef<number | null>(null);
  const connectLookupInfoFadeTimeoutRef = useRef<number | null>(null);
  const isFinished = snapshot.phase === 'finished' || snapshot.phase === 'completed';
  const isConsoleBlocked = isFinished && !consoleUnlocked;

  const I18N = useMemo(() => ({
    pl: {
      title: 'Android UI MCP Server - Startup Setup',
      language: 'Język',
      theme: 'Motyw',
      light: 'Jasny',
      dark: 'Ciemny',
      progress: 'Postęp',
      wizard: 'Kreator',
      diagnostics: 'Diagnostyka',
      socket: 'Socket',
      socketInactiveUsb: 'inactive (USB)',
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
      finished: 'Setup zakończony poprawnie. Konsola jest już nieaktywna.',
      browseConsole: 'Przeglądaj konsolę',
      consoleInactive: 'Konsola nieaktywna po zakończeniu setupu',
      consoleReadonly: 'Tryb tylko do odczytu',
      wizardReadonly: 'Informacje',
      wizardOverlayCompleted: 'Zakończono konfigurację',
      autoScroll: 'Auto Scroll',
      on: 'ON',
      off: 'OFF',
      statusSelectedUsb: 'Wybrano USB.',
      statusSelectedWifi: 'Wybrano WiFi.',
      statusMethodSelected: 'Wybrano metodę: {method}.',
      statusManualAccepted: 'Dane ręczne parowania przyjęte.',
      statusConnectAccepted: 'Dane końcowego połączenia przyjęte. Finalizuję setup...',
      bootstrapError: 'Błąd bootstrap',
      socketError: 'Błąd socket',
      logSetupStarted: 'Rozpoczęto setup (timeout: {seconds}s).',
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
      lastPollNever: 'nigdy',
      secAgo: 's temu'
    },
    en: {
      title: 'Android UI MCP Server - Startup Setup',
      language: 'Language',
      theme: 'Theme',
      light: 'Light',
      dark: 'Dark',
      progress: 'Progress',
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
      timeout: 'Timeout',
      lastPoll: 'Last poll',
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
      finished: 'Setup finished successfully. Console is now inactive.',
      browseConsole: 'Browse console',
      consoleInactive: 'Console is inactive after setup completion',
      consoleReadonly: 'Read-only mode',
      wizardReadonly: 'Information',
      wizardOverlayCompleted: 'Configuration completed',
      autoScroll: 'Auto Scroll',
      on: 'ON',
      off: 'OFF',
      statusSelectedUsb: 'USB selected.',
      statusSelectedWifi: 'WiFi selected.',
      statusMethodSelected: 'Method selected: {method}.',
      statusManualAccepted: 'Manual pairing data accepted.',
      statusConnectAccepted: 'Final connection data accepted. Finalizing setup...',
      bootstrapError: 'Bootstrap error',
      socketError: 'Socket error',
      logSetupStarted: 'Setup started (timeout: {seconds}s).',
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
      lastPollNever: 'never',
      secAgo: 's ago'
    },
    de: {
      title: 'Android UI MCP Server - Startup Setup',
      language: 'Sprache',
      theme: 'Design',
      light: 'Hell',
      dark: 'Dunkel',
      progress: 'Fortschritt',
      wizard: 'Assistent',
      diagnostics: 'Diagnose',
      socket: 'Socket',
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
      wizardReadonly: 'Informationen',
      wizardOverlayCompleted: 'Konfiguration abgeschlossen',
      finished: 'Setup erfolgreich abgeschlossen. Konsole ist jetzt inaktiv.',
      browseConsole: 'Konsole anzeigen',
      consoleInactive: 'Konsole nach Abschluss inaktiv',
      consoleReadonly: 'Nur-Lesen-Modus',
      autoScroll: 'Auto-Scroll',
      on: 'AN',
      off: 'AUS',
      statusSelectedUsb: 'USB ausgewählt.',
      statusSelectedWifi: 'WiFi ausgewählt.',
      statusMethodSelected: 'Methode gewählt: {method}.',
      statusManualAccepted: 'Manuelle Pairing-Daten übernommen.',
      statusConnectAccepted: 'Verbindungsdaten übernommen. Setup wird abgeschlossen...',
      bootstrapError: 'Bootstrap-Fehler',
      socketError: 'Socket-Fehler',
      lastPollNever: 'nie',
      secAgo: 's her'
    },
    fr: {
      title: 'Android UI MCP Server - Startup Setup',
      language: 'Langue',
      theme: 'Thème',
      light: 'Clair',
      dark: 'Sombre',
      progress: 'Progression',
      wizard: 'Assistant',
      diagnostics: 'Diagnostic',
      socket: 'Socket',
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
      wizardReadonly: 'Informations',
      wizardOverlayCompleted: 'Configuration terminée',
      finished: 'Configuration terminée avec succès. Console inactivée.',
      browseConsole: 'Parcourir la console',
      consoleInactive: 'Console inactive après la configuration',
      consoleReadonly: 'Mode lecture seule',
      autoScroll: 'Défilement auto',
      on: 'ON',
      off: 'OFF',
      statusSelectedUsb: 'USB sélectionné.',
      statusSelectedWifi: 'WiFi sélectionné.',
      statusMethodSelected: 'Méthode choisie : {method}.',
      statusManualAccepted: 'Données d’appairage manuel acceptées.',
      statusConnectAccepted: 'Données de connexion acceptées. Finalisation...',
      bootstrapError: 'Erreur bootstrap',
      socketError: 'Erreur socket',
      lastPollNever: 'jamais',
      secAgo: 's'
    },
    es: {
      title: 'Android UI MCP Server - Startup Setup',
      language: 'Idioma',
      theme: 'Tema',
      light: 'Claro',
      dark: 'Oscuro',
      progress: 'Progreso',
      wizard: 'Asistente',
      diagnostics: 'Diagnóstico',
      socket: 'Socket',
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
      wizardReadonly: 'Información',
      wizardOverlayCompleted: 'Configuración completada',
      finished: 'Configuración finalizada correctamente. Consola inactiva.',
      browseConsole: 'Explorar consola',
      consoleInactive: 'Consola inactiva al finalizar',
      consoleReadonly: 'Modo solo lectura',
      autoScroll: 'Auto Scroll',
      on: 'ON',
      off: 'OFF',
      statusSelectedUsb: 'USB seleccionado.',
      statusSelectedWifi: 'WiFi seleccionado.',
      statusMethodSelected: 'Método seleccionado: {method}.',
      statusManualAccepted: 'Datos manuales de emparejamiento aceptados.',
      statusConnectAccepted: 'Datos de conexión aceptados. Finalizando setup...',
      bootstrapError: 'Error de bootstrap',
      socketError: 'Error de socket',
      lastPollNever: 'nunca',
      secAgo: 's'
    },
    pt: {
      title: 'Android UI MCP Server - Startup Setup',
      language: 'Idioma',
      theme: 'Tema',
      light: 'Claro',
      dark: 'Escuro',
      progress: 'Progresso',
      wizard: 'Assistente',
      diagnostics: 'Diagnóstico',
      socket: 'Socket',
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
      wizardReadonly: 'Informações',
      wizardOverlayCompleted: 'Configuração concluída',
      finished: 'Configuração concluída com sucesso. Console inativo.',
      browseConsole: 'Navegar no console',
      consoleInactive: 'Console inativo após finalizar',
      consoleReadonly: 'Modo somente leitura',
      autoScroll: 'Rolagem auto',
      on: 'ON',
      off: 'OFF',
      statusSelectedUsb: 'USB selecionado.',
      statusSelectedWifi: 'WiFi selecionado.',
      statusMethodSelected: 'Método selecionado: {method}.',
      statusManualAccepted: 'Dados manuais de pareamento aceitos.',
      statusConnectAccepted: 'Dados de conexão aceitos. Finalizando setup...',
      bootstrapError: 'Erro de bootstrap',
      socketError: 'Erro de socket',
      lastPollNever: 'nunca',
      secAgo: 's atrás'
    },
    ru: {
      title: 'Android UI MCP Server - Startup Setup',
      language: 'Язык',
      theme: 'Тема',
      light: 'Светлая',
      dark: 'Тёмная',
      progress: 'Прогресс',
      wizard: 'Мастер',
      diagnostics: 'Диагностика',
      socket: 'Socket',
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
      wizardReadonly: 'Информация',
      wizardOverlayCompleted: 'Конфигурация завершена',
      finished: 'Настройка успешно завершена. Консоль неактивна.',
      browseConsole: 'Просмотреть консоль',
      consoleInactive: 'Консоль неактивна после завершения',
      consoleReadonly: 'Режим только чтения',
      autoScroll: 'Автопрокрутка',
      on: 'ON',
      off: 'OFF',
      statusSelectedUsb: 'Выбран USB.',
      statusSelectedWifi: 'Выбран WiFi.',
      statusMethodSelected: 'Выбран метод: {method}.',
      statusManualAccepted: 'Данные ручного сопряжения приняты.',
      statusConnectAccepted: 'Данные подключения приняты. Завершаю setup...',
      bootstrapError: 'Ошибка bootstrap',
      socketError: 'Ошибка socket',
      lastPollNever: 'никогда',
      secAgo: 'с назад'
    },
    zh: {
      title: 'Android UI MCP Server - Startup Setup',
      language: '语言',
      theme: '主题',
      light: '浅色',
      dark: '深色',
      progress: '进度',
      wizard: '向导',
      diagnostics: '诊断',
      socket: 'Socket',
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
      wizardReadonly: '信息',
      wizardOverlayCompleted: '配置已完成',
      finished: '设置已完成，控制台已停用。',
      browseConsole: '浏览控制台',
      consoleInactive: '设置完成后控制台已停用',
      consoleReadonly: '只读模式',
      autoScroll: '自动滚动',
      on: '开',
      off: '关',
      statusSelectedUsb: '已选择 USB。',
      statusSelectedWifi: '已选择 WiFi。',
      statusMethodSelected: '已选择方式：{method}。',
      statusManualAccepted: '已接收手动配对数据。',
      statusConnectAccepted: '已接收连接数据，正在完成 setup...',
      bootstrapError: 'Bootstrap 错误',
      socketError: 'Socket 错误',
      lastPollNever: '从未',
      secAgo: '秒前'
    },
    ja: {
      title: 'Android UI MCP Server - Startup Setup',
      language: '言語',
      theme: 'テーマ',
      light: 'ライト',
      dark: 'ダーク',
      progress: '進捗',
      wizard: 'ウィザード',
      diagnostics: '診断',
      socket: 'Socket',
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
      wizardReadonly: '情報',
      wizardOverlayCompleted: '設定が完了しました',
      finished: 'セットアップ完了。コンソールは無効です。',
      browseConsole: 'コンソールを閲覧',
      consoleInactive: 'セットアップ完了後、コンソールは非アクティブです',
      consoleReadonly: '読み取り専用モード',
      autoScroll: '自動スクロール',
      on: 'ON',
      off: 'OFF',
      statusSelectedUsb: 'USB を選択しました。',
      statusSelectedWifi: 'WiFi を選択しました。',
      statusMethodSelected: '方法を選択: {method}。',
      statusManualAccepted: '手動ペアリング情報を受信しました。',
      statusConnectAccepted: '接続情報を受信。セットアップを完了しています...',
      bootstrapError: 'Bootstrap エラー',
      socketError: 'Socket エラー',
      lastPollNever: 'なし',
      secAgo: '秒前'
    },
    ko: {
      title: 'Android UI MCP Server - Startup Setup',
      language: '언어',
      theme: '테마',
      light: '라이트',
      dark: '다크',
      progress: '진행률',
      wizard: '마법사',
      diagnostics: '진단',
      socket: 'Socket',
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
      wizardReadonly: '정보',
      wizardOverlayCompleted: '구성이 완료되었습니다',
      finished: '설정이 완료되었습니다. 콘솔은 비활성화되었습니다.',
      browseConsole: '콘솔 보기',
      consoleInactive: '설정 완료 후 콘솔 비활성화',
      consoleReadonly: '읽기 전용 모드',
      autoScroll: '자동 스크롤',
      on: 'ON',
      off: 'OFF',
      statusSelectedUsb: 'USB 선택됨.',
      statusSelectedWifi: 'WiFi 선택됨.',
      statusMethodSelected: '방법 선택: {method}.',
      statusManualAccepted: '수동 페어링 데이터가 적용되었습니다.',
      statusConnectAccepted: '연결 데이터 적용됨. 설정을 마무리 중...',
      bootstrapError: 'Bootstrap 오류',
      socketError: 'Socket 오류',
      lastPollNever: '없음',
      secAgo: '초 전'
    },
    ar: {
      title: 'Android UI MCP Server - Startup Setup',
      language: 'اللغة',
      theme: 'المظهر',
      light: 'فاتح',
      dark: 'داكن',
      progress: 'التقدم',
      wizard: 'المعالج',
      diagnostics: 'التشخيص',
      socket: 'Socket',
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
      wizardReadonly: 'معلومات',
      wizardOverlayCompleted: 'اكتملت التهيئة',
      finished: 'اكتمل الإعداد بنجاح. تم تعطيل وحدة التحكم.',
      browseConsole: 'استعراض وحدة التحكم',
      consoleInactive: 'وحدة التحكم غير نشطة بعد إكمال الإعداد',
      consoleReadonly: 'وضع القراءة فقط',
      autoScroll: 'تمرير تلقائي',
      on: 'تشغيل',
      off: 'إيقاف',
      statusSelectedUsb: 'تم اختيار USB.',
      statusSelectedWifi: 'تم اختيار WiFi.',
      statusMethodSelected: 'تم اختيار الطريقة: {method}.',
      statusManualAccepted: 'تم قبول بيانات الاقتران اليدوي.',
      statusConnectAccepted: 'تم قبول بيانات الاتصال. جاري إنهاء الإعداد...',
      bootstrapError: 'خطأ Bootstrap',
      socketError: 'خطأ Socket',
      lastPollNever: 'أبداً',
      secAgo: 'ث منذ'
    },
    hi: {
      title: 'Android UI MCP Server - Startup Setup',
      language: 'भाषा',
      theme: 'थीम',
      light: 'लाइट',
      dark: 'डार्क',
      progress: 'प्रगति',
      wizard: 'विज़ार्ड',
      diagnostics: 'डायग्नोस्टिक्स',
      socket: 'Socket',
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
      wizardReadonly: 'जानकारी',
      wizardOverlayCompleted: 'कॉन्फ़िगरेशन पूरा हुआ',
      finished: 'सेटअप सफलतापूर्वक पूरा हुआ। कंसोल निष्क्रिय है।',
      browseConsole: 'कंसोल देखें',
      consoleInactive: 'सेटअप पूरा होने के बाद कंसोल निष्क्रिय है',
      consoleReadonly: 'रीड-ओनली मोड',
      autoScroll: 'ऑटो स्क्रॉल',
      on: 'ON',
      off: 'OFF',
      statusSelectedUsb: 'USB चुना गया।',
      statusSelectedWifi: 'WiFi चुना गया।',
      statusMethodSelected: 'मेथड चुनी गई: {method}.',
      statusManualAccepted: 'मैनुअल पेयरिंग डेटा स्वीकार किया गया।',
      statusConnectAccepted: 'कनेक्शन डेटा स्वीकार। सेटअप पूरा किया जा रहा है...',
      bootstrapError: 'Bootstrap त्रुटि',
      socketError: 'Socket त्रुटि',
      lastPollNever: 'कभी नहीं',
      secAgo: 'सेकंड पहले'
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

  type TranslationKey = keyof typeof I18N.en;

  const t = (key: TranslationKey) => {
    const bundle = (I18N[activeLocale as keyof typeof I18N] || I18N.en) as Partial<typeof I18N.en>;
    return bundle[key] || I18N.en[key] || key;
  };

  const formatTemplate = (template: string, params: Record<string, string | number>) => {
    return template.replace(/\{(\w+)\}/g, (_match, key) => String(params[key] ?? ''));
  };

  const isNativeLogMessage = (level: string, message: string) => {
    if (level === 'TERMINAL') return true;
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
  const timeoutSec = Math.max(0, Math.round(snapshot.timeoutMs / 1000));

  useEffect(() => {
    setActiveLocale(detectLocale());
    setThemeMode(detectTheme());
  }, []);

  useEffect(() => {
    document.documentElement.setAttribute('data-theme', themeMode);
    document.documentElement.style.colorScheme = themeMode;
  }, [themeMode]);

  useEffect(() => {
    document.title = t('title');
  }, [activeLocale]);

  useEffect(() => {
    const loadBootstrap = async () => {
      try {
        const response = await fetch('/bootstrap', { cache: 'no-store' });
        if (!response.ok) {
          throw new Error(`HTTP ${response.status}`);
        }
        const payload = (await response.json()) as BootstrapPayload;
        setQrImage(payload.qrImageDataUrl);
        setServiceName(payload.serviceName);
        setAdbRuntime(payload.adb || null);
        setSnapshot(payload.diagnostics || EMPTY_SNAPSHOT);
      } catch (error) {
        setManualStatus(`${t('bootstrapError')}: ${String(error)}`);
      }
    };

    loadBootstrap();
  }, []);

  useEffect(() => {
    if (isFinished) {
      socketRef.current?.disconnect();
      socketRef.current = null;
      setSocketState('inactive');
      return;
    }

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
      if (!isFinished) {
        setManualStatus(`${t('socketError')}: ${error.message}`);
      }
    });

    socket.on('disconnect', () => {
      if (transportRef.current === 'usb' || isFinished) {
        setSocketState('inactive');
      }
    });

    socket.on('diagnostic-snapshot', (next: Snapshot) => {
      setSnapshot(next);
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
  }, [isFinished]);

  useEffect(() => {
    if (snapshot.suggestedConnectAddress && (!connectIp || !connectPort)) {
      const [ip, port] = snapshot.suggestedConnectAddress.split(':');
      if (ip && !connectIp) setConnectIp(ip);
      if (port && !connectPort) setConnectPort(port);
    }
  }, [snapshot.suggestedConnectAddress, connectIp, connectPort]);

  useEffect(() => {
    if (!isFinished) {
      setConsoleUnlocked(false);
    }
  }, [isFinished]);

  useEffect(() => {
    transportRef.current = snapshot.transport;
  }, [snapshot.transport]);

  const progressRatio = useMemo(() => {
    if (snapshot.transport === 'usb') {
      return snapshot.phase === 'completed' || snapshot.phase === 'finished' ? 100 : 50;
    }

    if (snapshot.transport !== 'wifi') return 10;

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

  const postJson = async (url: string, payload: unknown) => {
    const response = await fetch(url, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(payload)
    });
    const data = (await response.json()) as { success?: boolean; error?: string };
    if (!response.ok || !data.success) {
      throw new Error(data.error || `Request failed: ${response.status}`);
    }
  };

  const onSelectTransport = async (transport: 'usb' | 'wifi') => {
    setSnapshot((prev) => ({ ...prev, transport }));
    transportRef.current = transport;
    try {
      await postJson('/wizard/transport', { transport });
      setManualStatus(transport === 'usb' ? t('statusSelectedUsb') : t('statusSelectedWifi'));
    } catch (error) {
      setManualStatus(String(error));
    }
  };

  const onSelectPairingMethod = async (method: 'qr' | 'manual' | 'skip') => {
    setSnapshot((prev) => ({ ...prev, pairingMethod: method, transport: 'wifi' }));
    try {
      await postJson('/wizard/pairing-method', { method });
      setManualStatus(t('statusMethodSelected').replace('{method}', method.toUpperCase()));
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
    ? (adbVersionShort ? `${t('adbVersion')} ${adbVersionShort}` : t('adbVersion'))
    : `${t('adbVersion')}: ${t('adbMissing')}`;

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
  const isQrConnectDiscoveryStep = snapshot.transport === 'wifi'
    && snapshot.pairingMethod === 'qr'
    && (
      snapshot.phase === 'discovering-connect-endpoint'
      || snapshot.phase === 'waiting-connect-endpoint'
      || snapshot.phase === 'waiting-manual-fallback'
    );

  const connectEndpointAutoDiscoveryFailed = isQrConnectDiscoveryStep
    && !hasSuggestedConnectAddress
    && (
      snapshot.phase === 'waiting-manual-fallback'
      || /could not auto-detect connect endpoint|nie udało się automatycznie wykryć endpointu connect/i.test(snapshot.statusMessage)
    );

  const showConnectDiscoveryLoading = isQrConnectDiscoveryStep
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

  return (
    <ConfigProvider theme={antdTheme}>
      <div className="page">
        <Card className="main-card" variant="borderless">
          <Row justify="center" align="middle" gutter={[16, 12]}>
            <Col span={24}>
              <Space className="header-title-wrap" align="center" size={10}>
                <img className="header-logo" src={appLogo} alt="Android UI MCP Server" />
                <Typography.Title level={2} className="title header-title-centered">
                  {t('title')}
                </Typography.Title>
              </Space>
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
              </Space>
              </div>
            </Col>
          </Row>

          <Card className="progress-card">
            <Space direction="vertical" size={8} style={{ width: '100%' }}>
              <Space style={{ width: '100%', justifyContent: 'space-between' }}>
                <Typography.Text>{t('progress')}</Typography.Text>
                <Typography.Text strong>{currentStepIndex}/4</Typography.Text>
              </Space>
              <Progress percent={progressRatio} showInfo={false} strokeColor="#22c55e" />
            </Space>
          </Card>

          <Row gutter={[20, 20]}>
            <Col xs={24} lg={14}>
              <Card className="section-card" title={<Space><span aria-hidden>📶</span> {t('wizard')}</Space>}>
                <div className={isFinished ? 'wizard-readonly-wrap' : ''}>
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
                        value={snapshot.transport}
                        onChange={(event) => onSelectTransport(event.target.value as 'usb' | 'wifi')}
                        options={[
                          { label: t('usb'), value: 'usb' },
                          { label: t('wifi'), value: 'wifi' }
                        ]}
                      />
                    </Card>

                    {snapshot.transport === 'usb' && (
                      <Card className="step-card" size="small">
                        <Typography.Title level={5}>{t('usbConnectStep')}</Typography.Title>
                        <Typography.Paragraph type="secondary">
                          {t('usbConnectHint')}
                        </Typography.Paragraph>
                        <Space size={10} wrap>
                          <Button type="primary" className="connect-action-btn" onClick={onSubmitUsbConnect}>{t('usbConnectButton')}</Button>
                          {usbAttemptNumber > 0 && (
                            <Tag color="purple">{usbRetryBadgeText}</Tag>
                          )}
                        </Space>
                      </Card>
                    )}

                    {snapshot.transport === 'wifi' && (
                      <Card className="step-card" size="small">
                        <Typography.Title level={5}>{t('choosePairing')}</Typography.Title>
                        <Radio.Group
                          className="choice-group"
                          optionType="button"
                          buttonStyle="solid"
                          value={snapshot.pairingMethod}
                          onChange={(event) => onSelectPairingMethod(event.target.value as 'qr' | 'manual' | 'skip')}
                          options={[
                            { label: t('qr'), value: 'qr' },
                            { label: t('manual'), value: 'manual' },
                            { label: t('skipPairing'), value: 'skip' }
                          ]}
                        />
                      </Card>
                    )}

                    {snapshot.transport === 'wifi' && snapshot.pairingMethod === 'qr' && (
                      <Card className="step-card" size="small">
                        <Typography.Title level={5}>{t('qrStep')}</Typography.Title>
                        {qrImage
                          ? <img className="qr" src={qrImage} alt="ADB WiFi Pairing QR" />
                          : <Alert type="info" showIcon message={t('loadingQr')} />}
                        <Typography.Paragraph style={{ marginTop: 12 }}>
                          {t('serviceName')}: <Typography.Text code>{serviceName || '-'}</Typography.Text>
                        </Typography.Paragraph>
                      </Card>
                    )}

                    {snapshot.transport === 'wifi' && snapshot.pairingMethod === 'manual' && (
                      <Card className="step-card" size="small">
                        <Typography.Title level={5}>{t('manualStep')}</Typography.Title>
                        <Row gutter={[10, 10]}>
                          <Col xs={24} md={12}>
                            <Input value={pairingIp} onChange={(e) => setPairingIp(e.target.value)} placeholder={t('pairingIpPlaceholder')} />
                          </Col>
                          <Col xs={24} md={12}>
                            <Input value={pairingPort} onChange={(e) => setPairingPort(e.target.value)} placeholder={t('pairingPortPlaceholder')} />
                          </Col>
                          <Col span={24}>
                            <Input value={pairingCode} onChange={(e) => setPairingCode(e.target.value)} placeholder={t('pairingCodePlaceholder')} />
                          </Col>
                        </Row>
                        <Divider style={{ margin: '12px 0' }} />
                        <Button type="primary" onClick={onSubmitManualPair}>{t('pairManual')}</Button>
                      </Card>
                    )}

                    {snapshot.transport === 'wifi' && snapshot.pairingMethod && (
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
                            type="warning"
                            showIcon
                            message={t('connectLookupFailedManual')}
                          />
                        )}
                        <Row gutter={[10, 10]}>
                          <Col xs={24} md={12}>
                            <Input value={connectIp} onChange={(e) => setConnectIp(e.target.value)} placeholder={t('connectIpPlaceholder')} />
                          </Col>
                          <Col xs={24} md={12}>
                            <Input value={connectPort} onChange={(e) => setConnectPort(e.target.value)} placeholder={t('connectPortPlaceholder')} />
                          </Col>
                        </Row>
                        <Divider style={{ margin: '12px 0' }} />
                        <Button type="primary" className="connect-action-btn" onClick={onSubmitConnect}>{t('submitConnect')}</Button>
                      </Card>
                    )}

                    </Space>
                  </SimpleBar>
                  {isFinished && (
                    <div className="wizard-readonly-overlay">
                      <Typography.Text>{t('wizardOverlayCompleted')}</Typography.Text>
                    </div>
                  )}
                </div>
              </Card>

              {(manualStatus || isFinished) && (
                <Card className="section-card completion-card" title={t('wizardReadonly')}>
                  <Space direction="vertical" size={10} style={{ width: '100%' }}>
                    {manualStatus && (
                      <Alert
                        type={/error|błąd|erro|erreur|fehler|ошиб|错误|エラー|오류|त्रुटि|خطأ/i.test(manualStatus) ? 'error' : 'success'}
                        message={manualStatus}
                        showIcon
                      />
                    )}
                    {isFinished && <Alert type="success" showIcon message={t('finished')} />}
                  </Space>
                </Card>
              )}
            </Col>

            <Col xs={24} lg={10}>
              <Card className="section-card" title={<Space><span aria-hidden>{isFinished ? '✅' : '🔄'}</span> {t('diagnostics')}</Space>}>
                <Space direction="vertical" size={10} style={{ width: '100%' }}>
                  <Space wrap>
                    <Tag color={snapshot.statusLevel === 'error' ? 'red' : snapshot.statusLevel === 'warn' ? 'orange' : 'blue'}>
                      {statusLevelDisplay}
                    </Tag>
                    <Badge status={levelColor(socketState.toUpperCase()) as 'success' | 'processing' | 'error' | 'default' | 'warning'} text={`${t('socket')}: ${socketDisplay}`} />
                    <Typography.Text type="secondary">{t('phase')}: {phaseDisplay}</Typography.Text>
                  </Space>

                  <Typography.Text>{t('time')}: {elapsedSec}s • {t('timeout')}: {timeoutSec}s</Typography.Text>
                  <Typography.Text strong>{localizedStatusMessage}</Typography.Text>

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
                    {isFinished && isConsoleBlocked && (
                      <Button size="small" onClick={() => setConsoleUnlocked(true)}>
                        {t('browseConsole')}
                      </Button>
                    )}
                  </Space>

                  <Divider className="diagnostics-separator" />

                  <div className={isConsoleBlocked ? 'console-inactive-wrap' : ''}>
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
                    {isConsoleBlocked && (
                      <div className="console-overlay">
                        <Space direction="vertical" align="center" size={12}>
                          <span aria-hidden>✅</span>
                          <span>{t('consoleInactive')}</span>
                          <Button type="primary" onClick={() => setConsoleUnlocked(true)}>
                            {t('browseConsole')}
                          </Button>
                        </Space>
                      </div>
                    )}
                  </div>

                  {(isFinished && !isConsoleBlocked) && (
                    <Typography.Text type="secondary">{t('consoleReadonly')}</Typography.Text>
                  )}
                </Space>
              </Card>
            </Col>
          </Row>
        </Card>
      </div>
    </ConfigProvider>
  );
}
