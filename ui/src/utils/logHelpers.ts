import { SETUP_PHASES, type ParsedLogEntry } from '../types.js';
import { escapeRegex } from './formatHelpers.js';

/** Regex matching a setup-phase prefix (e.g. "pairing: ...") at the start of a log message. */
const SETUP_PHASE_PREFIX_REGEX = new RegExp(
  `^(${SETUP_PHASES.map(escapeRegex).join('|')}):\\s*(.*)$`,
  'i',
);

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
  if (/^mDNS\s+DIAG:/i.test(message)) return false;
  return /(^|\s)(mdns|daemon|device\s+offline|emulator|list of devices attached|performing streamed install|success\b|failure\b)/i.test(
    message,
  );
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
  formatTemplate: (
    template: string,
    params: Record<string, string | number>,
  ) => string,
): string => {
  const trimmed = message.trim();
  if (!trimmed) return trimmed;

  const phasePrefixMatch = trimmed.match(SETUP_PHASE_PREFIX_REGEX);
  if (phasePrefixMatch) {
    const phase = phasePrefixMatch[1];
    const translatedRest = translateUiLogMessage(
      phasePrefixMatch[2],
      t,
      formatTemplate,
    );
    return `${phase}: ${translatedRest}`;
  }

  const setupStartedMatch = trimmed.match(
    /^(?:Rozpoczęto setup|Setup started) \(timeout:\s*(\d+)s\)\.$/i,
  );
  if (setupStartedMatch) {
    return formatTemplate(t('logSetupStarted'), {
      seconds: setupStartedMatch[1],
    });
  }

  if (/^Rozpoczęto setup\.$/i.test(trimmed) || /^Setup started\.$/i.test(trimmed)) {
    return t('logSetupStartedNoTimeout');
  }

  if (
    /^Czekam na wybór transportu \(USB\/WiFi\)\.$/i.test(trimmed) ||
    /^Waiting for transport choice \(USB\/WiFi\)\.$/i.test(trimmed)
  ) {
    return t('logWaitingChoiceNoTimeout');
  }

  if (
    /^Niekompletne dane ręcznego parowania\.$/i.test(trimmed) ||
    /^Incomplete manual pairing data\.$/i.test(trimmed)
  ) {
    return t('logManualPairingIncomplete');
  }

  if (
    /^Inicjalizacja setupu WiFi\.\.\.$/i.test(trimmed) ||
    /^Initializing WiFi setup\.\.\.$/i.test(trimmed)
  ) {
    return t('logInitializingSetup');
  }

  if (
    /^Oczekiwanie na status\.\.\.$/i.test(trimmed) ||
    /^Waiting for status\.\.\.$/i.test(trimmed)
  ) {
    return t('logWaitingForStatus');
  }

  if (
    /^Startup UI build is unavailable\./i.test(trimmed) ||
    /^UI startowe nie jest dostępne\./i.test(trimmed)
  ) {
    return t('logStartupUiUnavailable');
  }

  if (
    /^Wybrano ręczne parowanie\./i.test(trimmed) ||
    /^Manual pairing selected\./i.test(trimmed)
  ) {
    return t('logManualPairingChosen');
  }

  const pairingEndpointMatch = trimmed.match(
    /^(?:Wykryto endpoint parowania|Pairing endpoint detected):\s*(.+?)\.\s*(?:Uruchamiam adb pair\.\.\.|Starting adb pair\.\.\.)$/i,
  );
  if (pairingEndpointMatch) {
    return formatTemplate(t('logPairingEndpointDetected'), {
      endpoint: pairingEndpointMatch[1],
    });
  }

  const qrSuccessMatch = trimmed.match(
    /^(?:QR pairing successful|Parowanie QR zakończone):\s*(.*)$/i,
  );
  if (qrSuccessMatch) {
    return formatTemplate(t('logQrPairingSuccess'), {
      result: qrSuccessMatch[1] || 'OK',
    });
  }

  const manualSuccessMatch = trimmed.match(
    /^(?:Manual pairing successful|Parowanie ręczne zakończone):\s*(.*)$/i,
  );
  if (manualSuccessMatch) {
    return formatTemplate(t('logManualPairingSuccess'), {
      result: manualSuccessMatch[1] || 'OK',
    });
  }

  const discoverConnectMatch = trimmed.match(
    /^(?:Szukam endpointu _adb-tls-connect dla hosta|Searching for _adb-tls-connect endpoint for host)\s+(.+?)\s*\((?:retry do|retry up to)\s*15s\)\.\.\.$/i,
  );
  if (discoverConnectMatch) {
    return formatTemplate(t('logDiscoverConnectEndpoint'), {
      host: discoverConnectMatch[1],
    });
  }

  const suggestedConnectMatch = trimmed.match(
    /^(?:Suggested connect endpoint|Sugerowany endpoint connect):\s*(.+)$/i,
  );
  if (suggestedConnectMatch) {
    return formatTemplate(t('logSuggestedConnectEndpoint'), {
      endpoint: suggestedConnectMatch[1],
    });
  }

  if (
    /^Nie udało się automatycznie wykryć endpointu connect\./i.test(trimmed) ||
    /^Could not auto-detect connect endpoint\./i.test(trimmed)
  ) {
    return t('logConnectEndpointNotFound');
  }

  if (
    /^(?:Krok 4: Podaj końcowe IP\/PORT połączenia i zatwierdź przyciskiem\.|Step 4: Podaj końcowe IP\/PORT połączenia i zatwierdź przyciskiem\.|Step 4: Provide final connection IP\/PORT and confirm using the button\.)$/i.test(
      trimmed,
    )
  ) {
    return t('logStep4Prompt');
  }

  if (
    /^(?:Automatycznie wykryto endpoint connect\. Finalizuję połączenie\.\.\.|Connect endpoint detected automatically\. Finalizing connection\.\.\.)$/i.test(
      trimmed,
    )
  ) {
    return t('logAutoConnectEndpointDetected');
  }

  if (
    /^(?:Wizard setup completed\. Kontynuuję uruchamianie serwera MCP\.|Setup kreatora zakończony\. Kontynuuję uruchamianie serwera MCP\.|Wizard setup completed\. Continuing MCP server startup\.)$/i.test(
      trimmed,
    )
  ) {
    return t('logWizardCompleted');
  }

  if (
    /^Nie podano danych ręcznego parowania w czasie oczekiwania\./i.test(trimmed) ||
    /^Manual pairing data was not provided before timeout\./i.test(trimmed)
  ) {
    return t('logManualPairingTimeout');
  }

  if (
    /^Nie podano końcowego Connect IP\/PORT w czasie setupu\./i.test(trimmed) ||
    /^Final connect IP\/PORT was not provided during setup timeout\./i.test(trimmed)
  ) {
    return t('logConnectTimeout');
  }

  if (
    /^Krok 2 \(USB\): Podłącz telefon przewodem i kliknij przycisk Connect\.$/i.test(
      trimmed,
    ) ||
    /^Step 2 \(USB\): Connect your phone via cable and click Connect\.$/i.test(trimmed)
  ) {
    return t('logUsbConnectPrompt');
  }

  if (
    /^Nie potwierdzono kroku USB Connect w czasie setupu\./i.test(trimmed) ||
    /^USB Connect step was not confirmed before timeout\./i.test(trimmed)
  ) {
    return t('logUsbConnectTimeout');
  }

  if (
    /^Wykonuję komendy ADB dla połączenia USB\.\.\.$/i.test(trimmed) ||
    /^Running ADB commands for USB connection\.\.\.$/i.test(trimmed)
  ) {
    return t('logUsbRunningCommands');
  }

  if (/^USB connect requested from wizard\.$/i.test(trimmed)) {
    return t('logUsbConnectRequested');
  }

  if (
    /^USB: uruchamiam adb start-server\.$/i.test(trimmed) ||
    /^USB: starting adb start-server\.$/i.test(trimmed)
  ) {
    return t('logUsbStartServer');
  }

  if (
    /^USB: przełączam transport adb usb\.$/i.test(trimmed) ||
    /^USB: switching adb transport to usb\.$/i.test(trimmed)
  ) {
    return t('logUsbSwitchTransport');
  }

  if (
    /^USB: czekam na urządzenie \(adb wait-for-device\)\.\.\.$/i.test(trimmed) ||
    /^USB: waiting for device \(adb wait-for-device\)\.\.\.$/i.test(trimmed)
  ) {
    return t('logUsbWaitingDevice');
  }

  const usbRetryStartServerMatch = trimmed.match(
    /^USB retry #(\d+):\s*(?:uruchamiam adb start-server\.|starting adb start-server\.)$/i,
  );
  if (usbRetryStartServerMatch) {
    return formatTemplate(t('logUsbRetryStartServer'), {
      attempt: usbRetryStartServerMatch[1],
    });
  }

  const usbRetrySwitchTransportMatch = trimmed.match(
    /^USB retry #(\d+):\s*(?:przełączam transport adb usb\.|switching adb transport to usb\.)$/i,
  );
  if (usbRetrySwitchTransportMatch) {
    return formatTemplate(t('logUsbRetrySwitchTransport'), {
      attempt: usbRetrySwitchTransportMatch[1],
    });
  }

  const usbRetryWaitingDeviceMatch = trimmed.match(
    /^USB retry #(\d+):\s*(?:czekam na urządzenie \(adb wait-for-device\)\.\.\.|waiting for device \(adb wait-for-device\)\.\.\.)$/i,
  );
  if (usbRetryWaitingDeviceMatch) {
    return formatTemplate(t('logUsbRetryWaitingDevice'), {
      attempt: usbRetryWaitingDeviceMatch[1],
    });
  }

  const usbAttemptRunMatch = trimmed.match(
    /^(?:Próba USB|USB attempt) #(\d+):\s*(?:Wykonuję komendy ADB dla połączenia USB\.\.\.|running ADB commands for USB connection\.\.\.)$/i,
  );
  if (usbAttemptRunMatch) {
    return formatTemplate(t('logUsbAttemptRunCommands'), {
      attempt: usbAttemptRunMatch[1],
    });
  }

  const usbAttemptStartServerFailedMatch = trimmed.match(
    /^(?:Próba USB|USB attempt) #(\d+):\s*ADB start-server failed:\s*(.+?)\.\s*(?:Popraw problem i kliknij Connect ponownie\.|Fix the issue and click Connect again\.)$/i,
  );
  if (usbAttemptStartServerFailedMatch) {
    return formatTemplate(t('logUsbAttemptStartServerFailed'), {
      attempt: usbAttemptStartServerFailedMatch[1],
      error: usbAttemptStartServerFailedMatch[2],
    });
  }

  const usbAttemptUsbFailedMatch = trimmed.match(
    /^(?:Próba USB|USB attempt) #(\d+):\s*ADB usb failed:\s*(.+?)\.\s*(?:Kliknij Connect ponownie\.|Click Connect again\.)$/i,
  );
  if (usbAttemptUsbFailedMatch) {
    return formatTemplate(t('logUsbAttemptUsbFailed'), {
      attempt: usbAttemptUsbFailedMatch[1],
      error: usbAttemptUsbFailedMatch[2],
    });
  }

  const usbAttemptWaitForDeviceFailedMatch = trimmed.match(
    /^(?:Próba USB|USB attempt) #(\d+):\s*USB wait-for-device failed:\s*(.+?)\.\s*(?:Kliknij Connect ponownie\.|Click Connect again\.)$/i,
  );
  if (usbAttemptWaitForDeviceFailedMatch) {
    return formatTemplate(t('logUsbAttemptWaitForDeviceFailed'), {
      attempt: usbAttemptWaitForDeviceFailedMatch[1],
      error: usbAttemptWaitForDeviceFailedMatch[2],
    });
  }

  const usbAttemptNoDeviceMatch = trimmed.match(
    /^(?:Próba USB|USB attempt) #(\d+):\s*(?:ADB nie wykrył aktywnego urządzenia USB po wait-for-device\. Kliknij Connect ponownie\.|ADB did not detect an active USB device after wait-for-device\. Click Connect again\.)$/i,
  );
  if (usbAttemptNoDeviceMatch) {
    return formatTemplate(t('logUsbAttemptNoDevice'), {
      attempt: usbAttemptNoDeviceMatch[1],
    });
  }

  const usbReadyMatch = trimmed.match(
    /^(?:Połączenie USB gotowe|USB connection ready):\s*(.+?)\.?$/i,
  );
  if (usbReadyMatch) {
    return formatTemplate(t('logUsbReady'), { device: usbReadyMatch[1] });
  }

  const mdnsSubnetHintMatch = trimmed.match(
    /^mDNS\s+DIAG:\s*Najczęstsza przyczyna to inna podsieć WiFi telefonu i komputera \(lub sieć gościnna\/AP isolation\)\. Host widzi lokalne zakresy:\s*(.+?)\.\s*Upewnij się, że telefon jest w tym samym segmencie LAN\.$/i,
  );
  if (mdnsSubnetHintMatch) {
    return formatTemplate(t('logMdnsSubnetHint'), {
      ranges: mdnsSubnetHintMatch[1],
    });
  }

  if (
    /^Wybrano WiFi\. Czekam na metodę parowania \(QR \/ ręczna\)\.$/i.test(trimmed) ||
    /^WiFi selected\. Waiting for pairing method \(QR \/ manual\)\.$/i.test(trimmed)
  ) {
    return t('logWifiChosen');
  }

  const scanningMdnsQrMatch = trimmed.match(
    /^(?:Skanuję mDNS dla usługi QR|Scanning mDNS for QR service):\s*(.+?)\.?$/i,
  );
  if (scanningMdnsQrMatch) {
    return formatTemplate(t('logScanningMdnsQr'), {
      serviceName: scanningMdnsQrMatch[1],
    });
  }

  if (
    /^Przełączono z QR na ręczne parowanie\. Czekam na IP\/PORT\/KOD\.$/i.test(trimmed) ||
    /^Switched from QR to manual pairing\. Waiting for IP\/PORT\/CODE\.$/i.test(trimmed)
  ) {
    return t('logSwitchedToManual');
  }

  if (
    /^Przełączono z QR na ręczne parowanie podczas skanowania mDNS\. Czekam na IP\/PORT\/KOD\.$/i.test(trimmed) ||
    /^Switched from QR to manual pairing during mDNS scan\. Waiting for IP\/PORT\/CODE\.$/i.test(trimmed)
  ) {
    return t('logSwitchedToManualDuringMdns');
  }

  const qrNotDetectedAlreadyConnectedMatch = trimmed.match(
    /^(?:Nie wykryto endpointu QR, ale urządzenie jest już połączone przez WiFi|QR endpoint not detected, but device is already connected via WiFi)\s*\(([^)]+)\)\.\s*(?:Pomijam adb pair\.|Skipping adb pair\.)$/i,
  );
  if (qrNotDetectedAlreadyConnectedMatch) {
    return formatTemplate(t('logQrNotDetectedAlreadyConnected'), {
      serial: qrNotDetectedAlreadyConnectedMatch[1],
    });
  }

  if (
    /^Nie wykryto endpointu QR\. Zresetuj kreator i spróbuj ponownie\.$/i.test(trimmed) ||
    /^QR endpoint not detected\. Reset the wizard and try again\.$/i.test(trimmed)
  ) {
    return t('logQrNotDetectedReset');
  }

  const qrEndpointDetectedMatch = trimmed.match(
    /^(?:Wykryto endpoint|Endpoint detected):\s*(.+?)\.\s*(?:Parowanie QR\.\.\.|QR pairing\.\.\.)$/i,
  );
  if (qrEndpointDetectedMatch) {
    return formatTemplate(t('logQrEndpointDetected'), {
      address: qrEndpointDetectedMatch[1],
    });
  }

  const qrPairingFailedMatch = trimmed.match(
    /^QR pairing failed:\s*(.+?)\.?$/i,
  );
  if (qrPairingFailedMatch) {
    return formatTemplate(t('logQrPairingFailed'), {
      error: qrPairingFailedMatch[1],
    });
  }

  if (
    /^Nie wykryto endpointu parowania QR w czasie oczekiwania\.$/i.test(trimmed) ||
    /^QR pairing endpoint was not detected before timeout\.$/i.test(trimmed)
  ) {
    return t('logQrEndpointTimeout');
  }

  if (
    /^Ręczne parowanie: czekam na IP\/PORT\/KOD\.\.\.$/i.test(trimmed) ||
    /^Manual pairing: waiting for IP\/PORT\/CODE\.\.\.$/i.test(trimmed)
  ) {
    return t('logManualPairingWaiting');
  }

  const manualPairingFailedMatch = trimmed.match(
    /^Manual pairing failed:\s*(.+?)\.?$/i,
  );
  if (manualPairingFailedMatch) {
    return formatTemplate(t('logManualPairingFailed'), {
      error: manualPairingFailedMatch[1],
    });
  }

  if (
    /^Nie podano końcowego Connect IP\/PORT\.$/i.test(trimmed) ||
    /^Final Connect IP\/PORT was not provided\.$/i.test(trimmed)
  ) {
    return t('logConnectNotProvided');
  }

  if (
    /^Wizard re-pairing complete\. Łączę z urządzeniem\.\.\.$/i.test(trimmed) ||
    /^Wizard re-pairing complete\. Connecting to device\.\.\.$/i.test(trimmed)
  ) {
    return t('logRepairingComplete');
  }

  const repairingFailedMatch = trimmed.match(
    /^Re-pairing failed:\s*(.+?)\.?$/i,
  );
  if (repairingFailedMatch) {
    return formatTemplate(t('logRepairingFailed'), {
      error: repairingFailedMatch[1],
    });
  }

  if (/^\[repairing\] Pairing address unknown\.$/i.test(trimmed)) {
    return t('logRepairingAddressUnknown');
  }

  if (
    /^Tylko WiFi jest obsługiwane przy ponownym parowaniu\. Wybierz WiFi\.$/i.test(trimmed) ||
    /^Only WiFi is supported for re-pairing\. Select WiFi\.$/i.test(trimmed)
  ) {
    return t('logWifiOnlyRepairing');
  }

  if (
    /^ADB server zatrzymany z panelu Web UI\.$/i.test(trimmed) ||
    /^ADB server stopped from Web UI panel\.$/i.test(trimmed)
  ) {
    return t('logAdbServerStopped');
  }

  if (
    /^ADB server zrestartowany z panelu Web UI\.$/i.test(trimmed) ||
    /^ADB server restarted from Web UI panel\.$/i.test(trimmed)
  ) {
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
  formatTemplate: (
    template: string,
    params: Record<string, string | number>,
  ) => string,
): ParsedLogEntry[] => {
  const regex = /^\[(?<iso>[^\]]+)\]\s+\[(?<level>[A-Z]+)\]\s*(?<message>.*)$/;
  return logs.map((line, index) => {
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
          second: '2-digit',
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

    const terminalSeverityMatch =
      level === 'TERMINAL'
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
      raw: line,
    };
  });
};
