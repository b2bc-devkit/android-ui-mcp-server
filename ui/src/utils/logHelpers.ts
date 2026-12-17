import { longestPrefixMatch } from '../hooks/useLogBuffer.js';
import { type ParsedLogEntry, SETUP_PHASES } from '../types.js';
import { escapeRegex } from './formatHelpers.js';

/** Regex matching a setup-phase prefix (e.g. "pairing: ...") at the start of a log message. */
const SETUP_PHASE_PREFIX_REGEX = new RegExp(
  `^(${SETUP_PHASES.map(escapeRegex).join('|')}):\\s*(.*)$`,
  'i',
);

const MDNS_DIAG_RE = /^mDNS\s+DIAG:/i;
const NATIVE_LOG_RE =
  /(^|\s)(mdns|daemon|device\s+offline|emulator|list of devices attached|performing streamed install|success\b|failure\b)/i;
const SETUP_STARTED_TIMEOUT_RE = /^(?:Rozpoczęto setup|Setup started) \(timeout:\s*(\d+)s\)\.$/i;
const SETUP_STARTED_PL_RE = /^Rozpoczęto setup\.$/i;
const SETUP_STARTED_EN_RE = /^Setup started\.$/i;
const WAITING_CHOICE_PL_RE = /^Czekam na wybór transportu \(USB\/WiFi\)\.$/i;
const WAITING_CHOICE_EN_RE = /^Waiting for transport choice \(USB\/WiFi\)\.$/i;
const MANUAL_PAIRING_INCOMPLETE_PL_RE = /^Niekompletne dane ręcznego parowania\.$/i;
const MANUAL_PAIRING_INCOMPLETE_EN_RE = /^Incomplete manual pairing data\.$/i;
const INITIALIZING_SETUP_PL_RE = /^Inicjalizacja setupu WiFi\.\.\.$/i;
const INITIALIZING_SETUP_EN_RE = /^Initializing WiFi setup\.\.\.$/i;
const WAITING_FOR_STATUS_PL_RE = /^Oczekiwanie na status\.\.\.$/i;
const WAITING_FOR_STATUS_EN_RE = /^Waiting for status\.\.\.$/i;
const STARTUP_UI_UNAVAILABLE_EN_RE = /^Startup UI build is unavailable\./i;
const STARTUP_UI_UNAVAILABLE_PL_RE = /^UI startowe nie jest dostępne\./i;
const MANUAL_PAIRING_CHOSEN_PL_RE = /^Wybrano ręczne parowanie\./i;
const MANUAL_PAIRING_CHOSEN_EN_RE = /^Manual pairing selected\./i;
const PAIRING_ENDPOINT_DETECTED_RE =
  /^(?:Wykryto endpoint parowania|Pairing endpoint detected):\s*(.+?)\.\s*(?:Uruchamiam adb pair\.\.\.|Starting adb pair\.\.\.)$/i;
const QR_PAIRING_SUCCESS_RE = /^(?:QR pairing successful|Parowanie QR zakończone):\s*(.*)$/i;
const MANUAL_PAIRING_SUCCESS_RE =
  /^(?:Manual pairing successful|Parowanie ręczne zakończone):\s*(.*)$/i;
const DISCOVER_CONNECT_ENDPOINT_RE =
  /^(?:Szukam endpointu _adb-tls-connect dla hosta|Searching for _adb-tls-connect endpoint for host)\s+(.+?)\s*\((?:retry do|retry up to)\s*15s\)\.\.\.$/i;
const SUGGESTED_CONNECT_ENDPOINT_RE =
  /^(?:Suggested connect endpoint|Sugerowany endpoint connect):\s*(.+)$/i;
const CONNECT_ENDPOINT_NOT_FOUND_PL_RE = /^Nie udało się automatycznie wykryć endpointu connect\./i;
const CONNECT_ENDPOINT_NOT_FOUND_EN_RE = /^Could not auto-detect connect endpoint\./i;
const SEARCHING_PAIRING_ENDPOINT_RE =
  /^(?:Szukam endpointu _adb-tls-pairing|Searching for _adb-tls-pairing endpoint)\s*\((?:retry do|retry up to)\s*10min\)\.\.\.$/i;
const PAIRING_ENDPOINT_DISCOVERED_RE =
  /^(?:Wykryto endpoint parowania automatycznie|Pairing endpoint auto-detected):\s*(.+?)\.\s*(?:Wpisz kod parowania widoczny na telefonie\.|Enter the pairing code shown on your phone\.)$/i;
const PAIRING_ENDPOINT_NOT_FOUND_PL_RE =
  /^Nie udało się automatycznie wykryć endpointu parowania\. Wpisz ręcznie IP\/PORT\.$/i;
const PAIRING_ENDPOINT_NOT_FOUND_EN_RE = /^Could not auto-detect pairing endpoint\./i;
const STEP4_PROMPT_RE =
  /^(?:Krok 4: Podaj końcowe IP\/PORT połączenia i zatwierdź przyciskiem\.|Step 4: Podaj końcowe IP\/PORT połączenia i zatwierdź przyciskiem\.|Step 4: Provide final connection IP\/PORT and confirm using the button\.)$/i;
const AUTO_CONNECT_ENDPOINT_DETECTED_RE =
  /^(?:Automatycznie wykryto endpoint connect\. Finalizuję połączenie\.\.\.|Connect endpoint detected automatically\. Finalizing connection\.\.\.)$/i;
const WIZARD_COMPLETED_RE =
  /^(?:Wizard setup completed\. Kontynuuję uruchamianie serwera MCP\.|Setup kreatora zakończony\. Kontynuuję uruchamianie serwera MCP\.|Wizard setup completed\. Continuing MCP server startup\.)$/i;
const MANUAL_PAIRING_TIMEOUT_PL_RE =
  /^Nie podano danych ręcznego parowania w czasie oczekiwania\./i;
const MANUAL_PAIRING_TIMEOUT_EN_RE = /^Manual pairing data was not provided before timeout\./i;
const CONNECT_TIMEOUT_PL_RE = /^Nie podano końcowego Connect IP\/PORT w czasie setupu\./i;
const CONNECT_TIMEOUT_EN_RE = /^Final connect IP\/PORT was not provided during setup timeout\./i;
const USB_CONNECT_PROMPT_PL_RE =
  /^Krok 2 \(USB\): Podłącz telefon przewodem i kliknij przycisk Connect\.$/i;
const USB_CONNECT_PROMPT_EN_RE =
  /^Step 2 \(USB\): Connect your phone via cable and click Connect\.$/i;
const USB_CONNECT_TIMEOUT_PL_RE = /^Nie potwierdzono kroku USB Connect w czasie setupu\./i;
const USB_CONNECT_TIMEOUT_EN_RE = /^USB Connect step was not confirmed before timeout\./i;
const USB_RUNNING_COMMANDS_PL_RE = /^Wykonuję komendy ADB dla połączenia USB\.\.\.$/i;
const USB_RUNNING_COMMANDS_EN_RE = /^Running ADB commands for USB connection\.\.\.$/i;
const USB_CONNECT_REQUESTED_RE = /^USB connect requested from wizard\.$/i;
const USB_START_SERVER_PL_RE = /^USB: uruchamiam adb start-server\.$/i;
const USB_START_SERVER_EN_RE = /^USB: starting adb start-server\.$/i;
const USB_SWITCH_TRANSPORT_PL_RE = /^USB: przełączam transport adb usb\.$/i;
const USB_SWITCH_TRANSPORT_EN_RE = /^USB: switching adb transport to usb\.$/i;
const USB_WAITING_DEVICE_PL_RE = /^USB: czekam na urządzenie \(adb wait-for-device\)\.\.\.$/i;
const USB_WAITING_DEVICE_EN_RE = /^USB: waiting for device \(adb wait-for-device\)\.\.\.$/i;
const USB_RETRY_START_SERVER_RE =
  /^USB retry #(\d+):\s*(?:uruchamiam adb start-server\.|starting adb start-server\.)$/i;
const USB_RETRY_SWITCH_TRANSPORT_RE =
  /^USB retry #(\d+):\s*(?:przełączam transport adb usb\.|switching adb transport to usb\.)$/i;
const USB_RETRY_WAITING_DEVICE_RE =
  /^USB retry #(\d+):\s*(?:czekam na urządzenie \(adb wait-for-device\)\.\.\.|waiting for device \(adb wait-for-device\)\.\.\.)$/i;
const USB_ATTEMPT_RUN_RE =
  /^(?:Próba USB|USB attempt) #(\d+):\s*(?:Wykonuję komendy ADB dla połączenia USB\.\.\.|running ADB commands for USB connection\.\.\.)$/i;
const USB_ATTEMPT_START_SERVER_FAILED_RE =
  /^(?:Próba USB|USB attempt) #(\d+):\s*ADB start-server failed:\s*(.+?)\.\s*(?:Popraw problem i kliknij Connect ponownie\.|Fix the issue and click Connect again\.)$/i;
const USB_ATTEMPT_USB_FAILED_RE =
  /^(?:Próba USB|USB attempt) #(\d+):\s*ADB usb failed:\s*(.+?)\.\s*(?:Kliknij Connect ponownie\.|Click Connect again\.)$/i;
const USB_ATTEMPT_WAIT_FOR_DEVICE_FAILED_RE =
  /^(?:Próba USB|USB attempt) #(\d+):\s*USB wait-for-device failed:\s*(.+?)\.\s*(?:Kliknij Connect ponownie\.|Click Connect again\.)$/i;
const USB_ATTEMPT_NO_DEVICE_RE =
  /^(?:Próba USB|USB attempt) #(\d+):\s*(?:ADB nie wykrył aktywnego urządzenia USB po wait-for-device\. Kliknij Connect ponownie\.|ADB did not detect an active USB device after wait-for-device\. Click Connect again\.)$/i;
const USB_READY_RE = /^(?:Połączenie USB gotowe|USB connection ready):\s*(.+?)\.?$/i;
const MDNS_SUBNET_HINT_RE =
  /^mDNS\s+DIAG:\s*Najczęstsza przyczyna to inna podsieć WiFi telefonu i komputera \(lub sieć gościnna\/AP isolation\)\. Host widzi lokalne zakresy:\s*(.+?)\.\s*Upewnij się, że telefon jest w tym samym segmencie LAN\.$/i;
const WIFI_CHOSEN_PL_RE = /^Wybrano WiFi\. Czekam na metodę parowania \(QR \/ ręczna\)\.$/i;
const WIFI_CHOSEN_EN_RE = /^WiFi selected\. Waiting for pairing method \(QR \/ manual\)\.$/i;
const SCANNING_MDNS_QR_RE =
  /^(?:Skanuję mDNS dla usługi QR|Scanning mDNS for QR service):\s*(.+?)\.?$/i;
const SWITCHED_TO_MANUAL_PL_RE =
  /^Przełączono z QR na ręczne parowanie\. Czekam na IP\/PORT\/KOD\.$/i;
const SWITCHED_TO_MANUAL_EN_RE =
  /^Switched from QR to manual pairing\. Waiting for IP\/PORT\/CODE\.$/i;
const SWITCHED_TO_MANUAL_DURING_MDNS_PL_RE =
  /^Przełączono z QR na ręczne parowanie podczas skanowania mDNS\. Czekam na IP\/PORT\/KOD\.$/i;
const SWITCHED_TO_MANUAL_DURING_MDNS_EN_RE =
  /^Switched from QR to manual pairing during mDNS scan\. Waiting for IP\/PORT\/CODE\.$/i;
const QR_NOT_DETECTED_ALREADY_CONNECTED_RE =
  /^(?:Nie wykryto endpointu QR, ale urządzenie jest już połączone przez WiFi|QR endpoint not detected, but device is already connected via WiFi)\s*\(([^)]+)\)\.\s*(?:Pomijam adb pair\.|Skipping adb pair\.)$/i;
const QR_NOT_DETECTED_RESET_PL_RE =
  /^Nie wykryto endpointu QR\. Zresetuj kreator i spróbuj ponownie\.$/i;
const QR_NOT_DETECTED_RESET_EN_RE =
  /^QR endpoint not detected\. Reset the wizard and try again\.$/i;
const QR_ENDPOINT_DETECTED_RE =
  /^(?:Wykryto endpoint|Endpoint detected):\s*(.+?)\.\s*(?:Parowanie QR\.\.\.|QR pairing\.\.\.)$/i;
const QR_PAIRING_FAILED_RE = /^QR pairing failed:\s*(.+?)\.?$/i;
const QR_ENDPOINT_TIMEOUT_PL_RE = /^Nie wykryto endpointu parowania QR w czasie oczekiwania\.$/i;
const QR_ENDPOINT_TIMEOUT_EN_RE = /^QR pairing endpoint was not detected before timeout\.$/i;
const MANUAL_PAIRING_WAITING_PL_RE = /^Ręczne parowanie: czekam na IP\/PORT\/KOD\.\.\.$/i;
const MANUAL_PAIRING_WAITING_EN_RE = /^Manual pairing: waiting for IP\/PORT\/CODE\.\.\.$/i;
const MANUAL_PAIRING_FAILED_RE = /^Manual pairing failed:\s*(.+?)\.?$/i;
const CONNECT_NOT_PROVIDED_PL_RE = /^Nie podano końcowego Connect IP\/PORT\.$/i;
const CONNECT_NOT_PROVIDED_EN_RE = /^Final Connect IP\/PORT was not provided\.$/i;
const REPAIRING_COMPLETE_PL_RE = /^Wizard re-pairing complete\. Łączę z urządzeniem\.\.\.$/i;
const REPAIRING_COMPLETE_EN_RE = /^Wizard re-pairing complete\. Connecting to device\.\.\.$/i;
const REPAIRING_FAILED_RE = /^Re-pairing failed:\s*(.+?)\.?$/i;
const REPAIRING_ADDRESS_UNKNOWN_RE = /^\[repairing\] Pairing address unknown\.$/i;
const WIFI_ONLY_REPAIRING_PL_RE =
  /^Tylko WiFi jest obsługiwane przy ponownym parowaniu\. Wybierz WiFi\.$/i;
const WIFI_ONLY_REPAIRING_EN_RE = /^Only WiFi is supported for re-pairing\. Select WiFi\.$/i;
const ADB_SERVER_STOPPED_PL_RE = /^ADB server zatrzymany z panelu Web UI\.$/i;
const ADB_SERVER_STOPPED_EN_RE = /^ADB server stopped from Web UI panel\.$/i;
const ADB_SERVER_RESTARTED_PL_RE = /^ADB server zrestartowany z panelu Web UI\.$/i;
const ADB_SERVER_RESTARTED_EN_RE = /^ADB server restarted from Web UI panel\.$/i;
const LOG_LINE_RE = /^\[(?<iso>[^\]]+)\]\s+\[(?<level>[A-Z]+)\]\s*(?<message>.*)$/;
const TERMINAL_SEVERITY_RE = /^\[(INFO|WARN|WARNING|ERROR|FATAL)\]/i;
/** All leading `[…]` groups at the start of a message — scanned for the
 * first valid component tag. */
const LEADING_TAG_GROUPS_RE = /^((?:\[[^\]]*\]\s*)+)/;
const TAG_GROUP_RE = /\[([^\]]+)\]/g;
/** A valid component tag starts with a letter/underscore and continues with
 * alphanumerics, underscores, hyphens, dots or `::` separators (e.g. `SCRCPY`,
 * `NET`, `UI-EVENT`, `daemon::run_mcp_tcp_listener`). This rejects ISO
 * timestamps (`[2026-11-02T…]`) and any other bracketed non-tags that can
 * appear when a raw line failed to parse. */
const COMPONENT_TAG_RE = /^[A-Za-z_][A-Za-z0-9_:.-]*$/;
/** Bracketed level names that must not be mistaken for component tags when
 * scanning a raw (unparsed) line's leading groups. */
const LOG_LEVEL_TAG_NAMES = new Set([
  'TRACE',
  'DEBUG',
  'INFO',
  'WARN',
  'WARNING',
  'ERROR',
  'FATAL',
]);
/**
 * Component key for log lines that carry no `[TAG]` prefix (raw adb output,
 * TERMINAL echoes, unprefixed status lines). Kept in sync with the filter
 * label `logFilterOther`.
 */
export const LOG_COMPONENT_OTHER = 'other';

/**
 * Extract the canonical component key from a log message: the first leading
 * `[TAG]` group that looks like a component tag (`SCRCPY`, `NET`,
 * `daemon::run`, `app::show_main_window`). Bracketed junk — ISO timestamps
 * on lines that failed to parse, level tags like `[DEBUG]` — is skipped, so
 * untagged output falls back to {@link LOG_COMPONENT_OTHER}.
 *
 * Tags are canonicalized to lowercase after stripping the `::fn` suffix, so
 * equivalent tags with different casing (`app`, `App`, `APP`) fold into one
 * filter entry instead of three.
 */
export function extractLogComponent(message: string): string {
  const leading = message.match(LEADING_TAG_GROUPS_RE)?.[1];
  if (!leading) return LOG_COMPONENT_OTHER;
  for (const match of leading.matchAll(TAG_GROUP_RE)) {
    const tag = match[1].trim();
    if (!COMPONENT_TAG_RE.test(tag)) continue;
    if (LOG_LEVEL_TAG_NAMES.has(tag.toUpperCase())) continue;
    return tag.split('::')[0].toLowerCase();
  }
  return LOG_COMPONENT_OTHER;
}

/**
 * Component tag → Codicon alias for the glyph shown next to the component in
 * the filter dropdown and in log rows. Where a tag belongs to a dock
 * section, the icon deliberately matches the section's strip icon; the rest
 * are semantic (adb is the USB bridge, scrcpy streams video, uia2 clicks the
 * UI). Unknown tags fall back to the generic log glyph in
 * {@link componentIconName}.
 */
const COMPONENT_ICON_NAMES: Record<string, string> = {
  adb: 'usb',
  agentslist: 'robot',
  app: 'app-window',
  daemon: 'server',
  diagnostics: 'sync',
  emulator: 'device-mobile',
  emulator_cache: 'device-mobile',
  emulatorrow: 'device-mobile',
  emulatorsection: 'device-mobile',
  errorboundary: 'error',
  header: 'panel-top',
  host: 'device-desktop',
  livepreviewsection: 'eye',
  mcp: 'network',
  net: 'wifi',
  scrcpy: 'video',
  scrcpy_manager: 'video',
  sessionhelpers: 'vm-connect',
  sessionrow: 'vm-connect',
  start_live_preview: 'eye',
  toolprogress: 'history',
  toolslist: 'tools',
  uia2: 'mouse-pointer-click',
  'ui-event': 'zap',
  usecreateemulator: 'device-mobile',
  useemulatoractions: 'device-mobile',
  useemulators: 'device-mobile',
  useerrortoast: 'error',
  uselivepreview: 'eye',
  usesetupclients: 'gear',
  usesnapshotfeed: 'database',
  usetools: 'tools',
  useuievents: 'zap',
  xtermconsole: 'terminal',
};

/**
 * Codicon alias for a component tag — the per-tag glyph where known, the
 * generic scroll-text log glyph otherwise (including untagged `other`).
 */
export function componentIconName(component: string): string {
  return COMPONENT_ICON_NAMES[component] ?? 'scroll-text';
}

/**
 * Determines whether a log message is native ADB output that should NOT be translated.
 *
 * Terminal-level messages and common ADB daemon/device/emulator status lines are
 * considered native and are passed through unchanged.
 *
 * @param level - The log severity level (e.g. INFO, WARN, TERMINAL).
 * @param message - The raw log message text.
 * @returns `true` if the message is native ADB output and should not be translated.
 */
const isNativeLogMessage = (level: string, message: string): boolean => {
  if (level === 'TERMINAL') return true;
  if (MDNS_DIAG_RE.test(message)) return false;
  return NATIVE_LOG_RE.test(message);
};

/**
 * Translates a UI log message from English/Polish into the active locale.
 *
 * The function matches the message against a series of regex patterns covering
 * setup lifecycle events (start, waiting, pairing, WiFi init, USB steps, retries,
 * failures, etc.). Both Polish and English source variants are matched. When a
 * pattern matches, the corresponding translation key is fetched via `t()` and
 * formatted with `formatTemplate()` substituting any captured groups.
 *
 * Messages prefixed with a setup phase (e.g. "pairing: ...") are recursively
 * translated so that only the trailing portion is matched against the patterns.
 *
 * @param message - The raw log message text to translate.
 * @param t - Translation function mapping a locale key to its localized string.
 * @param formatTemplate - Helper that substitutes `{key}` placeholders in a template.
 * @returns The translated message, or the trimmed original if no pattern matched.
 */
export const translateUiLogMessage = (
  message: string,
  t: (key: string) => string,
  formatTemplate: (template: string, params: Record<string, string | number>) => string,
): string => {
  const trimmed = message.trim();
  if (!trimmed) return trimmed;

  const phasePrefixMatch = trimmed.match(SETUP_PHASE_PREFIX_REGEX);
  if (phasePrefixMatch) {
    const phase = phasePrefixMatch[1];
    const translatedRest = translateUiLogMessage(phasePrefixMatch[2], t, formatTemplate);
    return `${phase}: ${translatedRest}`;
  }

  const setupStartedMatch = trimmed.match(SETUP_STARTED_TIMEOUT_RE);
  if (setupStartedMatch) {
    return formatTemplate(t('logSetupStarted'), {
      seconds: setupStartedMatch[1],
    });
  }

  if (SETUP_STARTED_PL_RE.test(trimmed) || SETUP_STARTED_EN_RE.test(trimmed)) {
    return t('logSetupStartedNoTimeout');
  }

  if (WAITING_CHOICE_PL_RE.test(trimmed) || WAITING_CHOICE_EN_RE.test(trimmed)) {
    return t('logWaitingChoiceNoTimeout');
  }

  if (
    MANUAL_PAIRING_INCOMPLETE_PL_RE.test(trimmed) ||
    MANUAL_PAIRING_INCOMPLETE_EN_RE.test(trimmed)
  ) {
    return t('logManualPairingIncomplete');
  }

  if (INITIALIZING_SETUP_PL_RE.test(trimmed) || INITIALIZING_SETUP_EN_RE.test(trimmed)) {
    return t('logInitializingSetup');
  }

  if (WAITING_FOR_STATUS_PL_RE.test(trimmed) || WAITING_FOR_STATUS_EN_RE.test(trimmed)) {
    return t('logWaitingForStatus');
  }

  if (STARTUP_UI_UNAVAILABLE_EN_RE.test(trimmed) || STARTUP_UI_UNAVAILABLE_PL_RE.test(trimmed)) {
    return t('logStartupUiUnavailable');
  }

  if (MANUAL_PAIRING_CHOSEN_PL_RE.test(trimmed) || MANUAL_PAIRING_CHOSEN_EN_RE.test(trimmed)) {
    return t('logManualPairingChosen');
  }

  const pairingEndpointMatch = trimmed.match(PAIRING_ENDPOINT_DETECTED_RE);
  if (pairingEndpointMatch) {
    return formatTemplate(t('logPairingEndpointDetected'), {
      endpoint: pairingEndpointMatch[1],
    });
  }

  const qrSuccessMatch = trimmed.match(QR_PAIRING_SUCCESS_RE);
  if (qrSuccessMatch) {
    return formatTemplate(t('logQrPairingSuccess'), {
      result: qrSuccessMatch[1] || 'OK',
    });
  }

  const manualSuccessMatch = trimmed.match(MANUAL_PAIRING_SUCCESS_RE);
  if (manualSuccessMatch) {
    return formatTemplate(t('logManualPairingSuccess'), {
      result: manualSuccessMatch[1] || 'OK',
    });
  }

  const discoverConnectMatch = trimmed.match(DISCOVER_CONNECT_ENDPOINT_RE);
  if (discoverConnectMatch) {
    return formatTemplate(t('logDiscoverConnectEndpoint'), {
      host: discoverConnectMatch[1],
    });
  }

  const suggestedConnectMatch = trimmed.match(SUGGESTED_CONNECT_ENDPOINT_RE);
  if (suggestedConnectMatch) {
    return formatTemplate(t('logSuggestedConnectEndpoint'), {
      endpoint: suggestedConnectMatch[1],
    });
  }

  if (
    CONNECT_ENDPOINT_NOT_FOUND_PL_RE.test(trimmed) ||
    CONNECT_ENDPOINT_NOT_FOUND_EN_RE.test(trimmed)
  ) {
    return t('logConnectEndpointNotFound');
  }

  if (SEARCHING_PAIRING_ENDPOINT_RE.test(trimmed)) {
    return t('logSearchingPairingEndpoint');
  }

  const pairingEndpointDiscoveredMatch = trimmed.match(PAIRING_ENDPOINT_DISCOVERED_RE);
  if (pairingEndpointDiscoveredMatch) {
    return formatTemplate(t('logPairingEndpointDiscovered'), {
      endpoint: pairingEndpointDiscoveredMatch[1],
    });
  }

  if (
    PAIRING_ENDPOINT_NOT_FOUND_PL_RE.test(trimmed) ||
    PAIRING_ENDPOINT_NOT_FOUND_EN_RE.test(trimmed)
  ) {
    return t('logPairingEndpointNotFound');
  }

  if (STEP4_PROMPT_RE.test(trimmed)) {
    return t('logStep4Prompt');
  }

  if (AUTO_CONNECT_ENDPOINT_DETECTED_RE.test(trimmed)) {
    return t('logAutoConnectEndpointDetected');
  }

  if (WIZARD_COMPLETED_RE.test(trimmed)) {
    return t('logWizardCompleted');
  }

  if (MANUAL_PAIRING_TIMEOUT_PL_RE.test(trimmed) || MANUAL_PAIRING_TIMEOUT_EN_RE.test(trimmed)) {
    return t('logManualPairingTimeout');
  }

  if (CONNECT_TIMEOUT_PL_RE.test(trimmed) || CONNECT_TIMEOUT_EN_RE.test(trimmed)) {
    return t('logConnectTimeout');
  }

  if (USB_CONNECT_PROMPT_PL_RE.test(trimmed) || USB_CONNECT_PROMPT_EN_RE.test(trimmed)) {
    return t('logUsbConnectPrompt');
  }

  if (USB_CONNECT_TIMEOUT_PL_RE.test(trimmed) || USB_CONNECT_TIMEOUT_EN_RE.test(trimmed)) {
    return t('logUsbConnectTimeout');
  }

  if (USB_RUNNING_COMMANDS_PL_RE.test(trimmed) || USB_RUNNING_COMMANDS_EN_RE.test(trimmed)) {
    return t('logUsbRunningCommands');
  }

  if (USB_CONNECT_REQUESTED_RE.test(trimmed)) {
    return t('logUsbConnectRequested');
  }

  if (USB_START_SERVER_PL_RE.test(trimmed) || USB_START_SERVER_EN_RE.test(trimmed)) {
    return t('logUsbStartServer');
  }

  if (USB_SWITCH_TRANSPORT_PL_RE.test(trimmed) || USB_SWITCH_TRANSPORT_EN_RE.test(trimmed)) {
    return t('logUsbSwitchTransport');
  }

  if (USB_WAITING_DEVICE_PL_RE.test(trimmed) || USB_WAITING_DEVICE_EN_RE.test(trimmed)) {
    return t('logUsbWaitingDevice');
  }

  const usbRetryStartServerMatch = trimmed.match(USB_RETRY_START_SERVER_RE);
  if (usbRetryStartServerMatch) {
    return formatTemplate(t('logUsbRetryStartServer'), {
      attempt: usbRetryStartServerMatch[1],
    });
  }

  const usbRetrySwitchTransportMatch = trimmed.match(USB_RETRY_SWITCH_TRANSPORT_RE);
  if (usbRetrySwitchTransportMatch) {
    return formatTemplate(t('logUsbRetrySwitchTransport'), {
      attempt: usbRetrySwitchTransportMatch[1],
    });
  }

  const usbRetryWaitingDeviceMatch = trimmed.match(USB_RETRY_WAITING_DEVICE_RE);
  if (usbRetryWaitingDeviceMatch) {
    return formatTemplate(t('logUsbRetryWaitingDevice'), {
      attempt: usbRetryWaitingDeviceMatch[1],
    });
  }

  const usbAttemptRunMatch = trimmed.match(USB_ATTEMPT_RUN_RE);
  if (usbAttemptRunMatch) {
    return formatTemplate(t('logUsbAttemptRunCommands'), {
      attempt: usbAttemptRunMatch[1],
    });
  }

  const usbAttemptStartServerFailedMatch = trimmed.match(USB_ATTEMPT_START_SERVER_FAILED_RE);
  if (usbAttemptStartServerFailedMatch) {
    return formatTemplate(t('logUsbAttemptStartServerFailed'), {
      attempt: usbAttemptStartServerFailedMatch[1],
      error: usbAttemptStartServerFailedMatch[2],
    });
  }

  const usbAttemptUsbFailedMatch = trimmed.match(USB_ATTEMPT_USB_FAILED_RE);
  if (usbAttemptUsbFailedMatch) {
    return formatTemplate(t('logUsbAttemptUsbFailed'), {
      attempt: usbAttemptUsbFailedMatch[1],
      error: usbAttemptUsbFailedMatch[2],
    });
  }

  const usbAttemptWaitForDeviceFailedMatch = trimmed.match(USB_ATTEMPT_WAIT_FOR_DEVICE_FAILED_RE);
  if (usbAttemptWaitForDeviceFailedMatch) {
    return formatTemplate(t('logUsbAttemptWaitForDeviceFailed'), {
      attempt: usbAttemptWaitForDeviceFailedMatch[1],
      error: usbAttemptWaitForDeviceFailedMatch[2],
    });
  }

  const usbAttemptNoDeviceMatch = trimmed.match(USB_ATTEMPT_NO_DEVICE_RE);
  if (usbAttemptNoDeviceMatch) {
    return formatTemplate(t('logUsbAttemptNoDevice'), {
      attempt: usbAttemptNoDeviceMatch[1],
    });
  }

  const usbReadyMatch = trimmed.match(USB_READY_RE);
  if (usbReadyMatch) {
    return formatTemplate(t('logUsbReady'), { device: usbReadyMatch[1] });
  }

  const mdnsSubnetHintMatch = trimmed.match(MDNS_SUBNET_HINT_RE);
  if (mdnsSubnetHintMatch) {
    return formatTemplate(t('logMdnsSubnetHint'), {
      ranges: mdnsSubnetHintMatch[1],
    });
  }

  if (WIFI_CHOSEN_PL_RE.test(trimmed) || WIFI_CHOSEN_EN_RE.test(trimmed)) {
    return t('logWifiChosen');
  }

  const scanningMdnsQrMatch = trimmed.match(SCANNING_MDNS_QR_RE);
  if (scanningMdnsQrMatch) {
    return formatTemplate(t('logScanningMdnsQr'), {
      serviceName: scanningMdnsQrMatch[1],
    });
  }

  if (SWITCHED_TO_MANUAL_PL_RE.test(trimmed) || SWITCHED_TO_MANUAL_EN_RE.test(trimmed)) {
    return t('logSwitchedToManual');
  }

  if (
    SWITCHED_TO_MANUAL_DURING_MDNS_PL_RE.test(trimmed) ||
    SWITCHED_TO_MANUAL_DURING_MDNS_EN_RE.test(trimmed)
  ) {
    return t('logSwitchedToManualDuringMdns');
  }

  const qrNotDetectedAlreadyConnectedMatch = trimmed.match(QR_NOT_DETECTED_ALREADY_CONNECTED_RE);
  if (qrNotDetectedAlreadyConnectedMatch) {
    return formatTemplate(t('logQrNotDetectedAlreadyConnected'), {
      serial: qrNotDetectedAlreadyConnectedMatch[1],
    });
  }

  if (QR_NOT_DETECTED_RESET_PL_RE.test(trimmed) || QR_NOT_DETECTED_RESET_EN_RE.test(trimmed)) {
    return t('logQrNotDetectedReset');
  }

  const qrEndpointDetectedMatch = trimmed.match(QR_ENDPOINT_DETECTED_RE);
  if (qrEndpointDetectedMatch) {
    return formatTemplate(t('logQrEndpointDetected'), {
      address: qrEndpointDetectedMatch[1],
    });
  }

  const qrPairingFailedMatch = trimmed.match(QR_PAIRING_FAILED_RE);
  if (qrPairingFailedMatch) {
    return formatTemplate(t('logQrPairingFailed'), {
      error: qrPairingFailedMatch[1],
    });
  }

  if (QR_ENDPOINT_TIMEOUT_PL_RE.test(trimmed) || QR_ENDPOINT_TIMEOUT_EN_RE.test(trimmed)) {
    return t('logQrEndpointTimeout');
  }

  if (MANUAL_PAIRING_WAITING_PL_RE.test(trimmed) || MANUAL_PAIRING_WAITING_EN_RE.test(trimmed)) {
    return t('logManualPairingWaiting');
  }

  const manualPairingFailedMatch = trimmed.match(MANUAL_PAIRING_FAILED_RE);
  if (manualPairingFailedMatch) {
    return formatTemplate(t('logManualPairingFailed'), {
      error: manualPairingFailedMatch[1],
    });
  }

  if (CONNECT_NOT_PROVIDED_PL_RE.test(trimmed) || CONNECT_NOT_PROVIDED_EN_RE.test(trimmed)) {
    return t('logConnectNotProvided');
  }

  if (REPAIRING_COMPLETE_PL_RE.test(trimmed) || REPAIRING_COMPLETE_EN_RE.test(trimmed)) {
    return t('logRepairingComplete');
  }

  const repairingFailedMatch = trimmed.match(REPAIRING_FAILED_RE);
  if (repairingFailedMatch) {
    return formatTemplate(t('logRepairingFailed'), {
      error: repairingFailedMatch[1],
    });
  }

  if (REPAIRING_ADDRESS_UNKNOWN_RE.test(trimmed)) {
    return t('logRepairingAddressUnknown');
  }

  if (WIFI_ONLY_REPAIRING_PL_RE.test(trimmed) || WIFI_ONLY_REPAIRING_EN_RE.test(trimmed)) {
    return t('logWifiOnlyRepairing');
  }

  if (ADB_SERVER_STOPPED_PL_RE.test(trimmed) || ADB_SERVER_STOPPED_EN_RE.test(trimmed)) {
    return t('logAdbServerStopped');
  }

  if (ADB_SERVER_RESTARTED_PL_RE.test(trimmed) || ADB_SERVER_RESTARTED_EN_RE.test(trimmed)) {
    return t('logAdbServerRestarted');
  }

  return trimmed;
};

/**
 * Parses raw log lines into structured {@link ParsedLogEntry} objects.
 *
 * Each line is expected to match the format `[ISO] [LEVEL] message`. The
 * timestamp is localized to `activeLocale`, the message is translated via
 * {@link translateUiLogMessage} (unless it is native ADB output), and for
 * `TERMINAL`-level lines an embedded severity tag (`[INFO]`, `[WARN]`, etc.)
 * is extracted into `terminalSeverity`.
 *
 * @param logs - Raw log lines to parse.
 * @param activeLocale - BCP-47 locale tag used for date/time formatting.
 * @param t - Translation function mapping a locale key to its localized string.
 * @param formatTemplate - Helper that substitutes `{key}` placeholders in a template.
 * @returns An array of parsed log entries.
 */
export const parseLogs = (
  logs: string[],
  activeLocale: string,
  t: (key: string) => string,
  formatTemplate: (template: string, params: Record<string, string | number>) => string,
  idOffset = 0,
): ParsedLogEntry[] => {
  return logs.map((line, index) => {
    const match = line.match(LOG_LINE_RE);
    const iso = match?.groups?.iso || '';
    const level = (match?.groups?.level || 'INFO').toUpperCase();
    const message = match?.groups?.message || line;

    const timestamp = iso ? new Date(iso) : new Date();
    const validDate = !Number.isNaN(timestamp.getTime());
    const localizedTime = validDate
      ? timestamp.toLocaleTimeString(activeLocale, {
          hour: '2-digit',
          minute: '2-digit',
          second: '2-digit',
          hour12: false,
          fractionalSecondDigits: 3,
        })
      : '--:--:--';

    const localizedDate = validDate
      ? timestamp.toLocaleDateString(activeLocale, {
          year: 'numeric',
          month: '2-digit',
          day: '2-digit',
        })
      : '--/--/----';

    const translatedMessage = isNativeLogMessage(level, message)
      ? message
      : translateUiLogMessage(message, t, formatTemplate);

    const terminalSeverityMatch = level === 'TERMINAL' ? message.match(TERMINAL_SEVERITY_RE) : null;

    const terminalSeverity = terminalSeverityMatch
      ? terminalSeverityMatch[1].toUpperCase().replace('WARNING', 'WARN')
      : null;

    // First leading `[TAG]` prefix names the component; function-path tags
    // (`[scrcpy_manager::Foo::bar]`) collapse to the module segment so the
    // filter list stays compact. See `extractLogComponent` for validation.
    const component = extractLogComponent(message);

    return {
      id: `${idOffset + index}-${line.length}`,
      level,
      terminalSeverity,
      component,
      message: translatedMessage,
      localizedDate,
      localizedTime,
      raw: line,
    };
  });
};

/**
 * Cache for {@link parseLogsIncremental} — pairs the parsed entries with the
 * raw line array that produced them.
 */
export interface ParsedLogsCache {
  /** Raw lines that produced `parsed` (1:1 alignment). */
  logs: string[];
  /** Parsed entries for `logs`. */
  parsed: ParsedLogEntry[];
}

/**
 * Incremental variant of {@link parseLogs}. `logs` is always `cache.logs`
 * with `d` head lines dropped (the 1000-line cap drains oldest first) and new
 * lines appended, so the unchanged prefix is reused verbatim and only the
 * appended lines pay the regex/`toLocale*`/translation cost.
 *
 * The overlap is located with {@link longestPrefixMatch} — the longest
 * prefix of `logs` occurring anywhere in `cache.logs` — instead of the first
 * index where `logs[0]` appears. Log lines repeat (polling, retries), so the
 * naive first-match search can lock onto an earlier duplicate right after a
 * ring-buffer shift and lose almost the whole reusable region.
 * Falls back to a full parse when no overlap exists (e.g.
 * `replaceServerLogs` reordering).
 *
 * @param cache - Previous `{ logs, parsed }` pair.
 * @param logs - Current raw log lines.
 * @param activeLocale - Locale for timestamp formatting.
 * @param t - Translation function mapping a locale key to its localized string.
 * @param formatTemplate - Helper that substitutes `{key}` placeholders in a template.
 * @returns A new {@link ParsedLogsCache} for the current `logs`.
 */
export const parseLogsIncremental = (
  cache: ParsedLogsCache,
  logs: string[],
  activeLocale: string,
  t: (key: string) => string,
  formatTemplate: (template: string, params: Record<string, string | number>) => string,
): ParsedLogsCache => {
  if (cache.logs === logs) return cache;

  const { start: drop, length: kept } = longestPrefixMatch(logs, cache.logs);

  const head = cache.parsed.slice(drop, drop + kept);
  // `id` embeds the line index, so re-number it when head lines were dropped.
  if (drop > 0) {
    for (let i = 0; i < head.length; i++) {
      head[i] = { ...head[i], id: `${i}-${head[i].raw.length}` };
    }
  }
  const parsed = head.concat(parseLogs(logs.slice(kept), activeLocale, t, formatTemplate, kept));
  return { logs, parsed };
};
