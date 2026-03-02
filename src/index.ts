/**
 * Android MCP Server - Main Entry Point
 * 
 * This server provides MCP (Model Context Protocol) tools for Android device
 * automation using ADB and UIAutomator2.
 */

import { Server } from '@modelcontextprotocol/sdk/server/index.js';
import { StdioServerTransport } from '@modelcontextprotocol/sdk/server/stdio.js';
import * as http from 'http';
import { spawn } from 'child_process';
import QRCode from 'qrcode';
import {
  CallToolRequestSchema,
  ListToolsRequestSchema,
  ErrorCode,
  McpError
} from '@modelcontextprotocol/sdk/types.js';
import { getAdbClient, type AdbClient } from './adb/adbClient.js';
import { getToolDefinitions, executeTool, listTools } from './tools/registry.js';

// Server metadata
const SERVER_NAME = 'Android UI MCP Server';
const SERVER_VERSION = '1.0.0';

interface StartupWifiConfig {
  connectAddress?: string;
  pairingAddress?: string;
  pairingCode?: string;
  alreadyPaired?: boolean;
}

interface CliWifiArgs {
  pairingAddress?: string;
  pairingIp?: string;
  pairingPort?: string;
  pairingCode?: string;
  connectAddress?: string;
  connectIp?: string;
  connectPort?: string;
}

function normalizeBool(value: string | undefined): boolean {
  if (!value) return false;
  const v = value.trim().toLowerCase();
  return v === '1' || v === 'true' || v === 'yes' || v === 'on';
}

function hasCliFlag(...flags: string[]): boolean {
  return process.argv.some((arg) => flags.includes(arg));
}

function getCliArgValue(...flags: string[]): string | undefined {
  for (let i = 0; i < process.argv.length; i++) {
    const arg = process.argv[i];

    for (const flag of flags) {
      if (arg === flag) {
        const next = process.argv[i + 1];
        if (next && !next.startsWith('--')) {
          return next.trim();
        }
      }

      if (arg.startsWith(`${flag}=`)) {
        return arg.slice(flag.length + 1).trim();
      }
    }
  }

  return undefined;
}

function composeAddress(ip?: string, port?: string): string | undefined {
  if (!ip) return undefined;
  if (!port) return ip;
  return `${ip}:${port}`;
}

function getCliWifiConfig(): CliWifiArgs {
  return {
    pairingAddress: getCliArgValue('--pairing-address', '--pair-address', '--adb-pair-address'),
    pairingIp: getCliArgValue('--pairing-ip', '--pair-ip', '--adb-pair-ip'),
    pairingPort: getCliArgValue('--pairing-port', '--pair-port', '--adb-pair-port'),
    pairingCode: getCliArgValue('--pairing-code', '--pair-code', '--adb-pair-code'),
    connectAddress: getCliArgValue('--connect-address', '--adb-connect-address', '--device-address'),
    connectIp: getCliArgValue('--connect-ip', '--device-ip', '--adb-connect-ip'),
    connectPort: getCliArgValue('--connect-port', '--device-port', '--adb-connect-port')
  };
}

function isForcedWifiPromptEnabled(): boolean {
  if (hasCliFlag('--force-wifi-prompt', '--wifi-setup')) {
    return true;
  }

  return normalizeBool(process.env.ADB_WIFI_FORCE_PROMPT);
}

function extractHost(ipWithPort: string): string {
  const idx = ipWithPort.indexOf(':');
  return idx === -1 ? ipWithPort : ipWithPort.slice(0, idx);
}

async function openUrlInBrowser(url: string): Promise<boolean> {
  try {
    if (process.platform === 'win32') {
      const child = spawn('cmd', ['/c', 'start', '', url], {
        detached: true,
        stdio: 'ignore',
        windowsHide: true
      });
      child.unref();
      return true;
    }

    if (process.platform === 'darwin') {
      const child = spawn('open', [url], { detached: true, stdio: 'ignore' });
      child.unref();
      return true;
    }

    const child = spawn('xdg-open', [url], { detached: true, stdio: 'ignore' });
    child.unref();
    return true;
  } catch {
    return false;
  }
}

function escapeHtml(value: string): string {
  return value
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;')
    .replace(/"/g, '&quot;')
    .replace(/'/g, '&#39;');
}

async function runQrPairingSetup(adbClient: AdbClient): Promise<StartupWifiConfig | null> {
  try {
    const setupTimeoutMsRaw = Number(process.env.ADB_WIFI_SETUP_TIMEOUT_MS ?? '180000');
    const setupTimeoutMs = Number.isFinite(setupTimeoutMsRaw) && setupTimeoutMsRaw > 0
      ? setupTimeoutMsRaw
      : 180000;
    const setupStartedAt = Date.now();

    type SetupStatusLevel = 'info' | 'warn' | 'error';
    type SetupPhase =
      | 'init'
      | 'waiting-choice'
      | 'discovering-pairing-endpoint'
      | 'pairing'
      | 'discovering-connect-endpoint'
      | 'waiting-manual-fallback'
      | 'completed'
      | 'timeout'
      | 'error';

    const diagnosticsLog: string[] = [];
    let setupPhase: SetupPhase = 'init';
    let setupStatusMessage = 'Inicjalizacja setupu WiFi...';
    let setupStatusLevel: SetupStatusLevel = 'info';

    const pushDiagnostic = (level: SetupStatusLevel, message: string): void => {
      const line = `[${new Date().toISOString()}] [${level.toUpperCase()}] ${message}`;
      diagnosticsLog.push(line);
      if (diagnosticsLog.length > 1000) {
        diagnosticsLog.splice(0, diagnosticsLog.length - 1000);
      }
      console.error(`[${level.toUpperCase()}] ${message}`);
    };

    const updateSetupStatus = (phase: SetupPhase, level: SetupStatusLevel, message: string): void => {
      setupPhase = phase;
      setupStatusLevel = level;
      setupStatusMessage = message;
      pushDiagnostic(level, `${phase}: ${message}`);
    };

    updateSetupStatus('init', 'info', `Rozpoczęto setup (timeout: ${Math.round(setupTimeoutMs / 1000)}s).`);

    const qrPayload = adbClient.createWifiQrPairingPayload();
    const qrImageDataUrl = await QRCode.toDataURL(qrPayload.qrPayload, {
      margin: 2,
      width: 360,
      errorCorrectionLevel: 'M'
    });

    let resolvedManualConfig: StartupWifiConfig | null = null;
    let manualResolve: ((value: StartupWifiConfig) => void) | null = null;
    const manualConfigPromise = new Promise<StartupWifiConfig>((resolve) => {
      manualResolve = resolve;
    });

    const setupServer = http.createServer((req, res) => {
      const requestUrl = req.url || '/';
      const parsedUrl = new URL(requestUrl, 'http://127.0.0.1');
      const pathname = parsedUrl.pathname;

      if (req.method === 'GET' && (pathname === '/' || pathname === '')) {
        const htmlContent = `<!doctype html>
<html lang="pl">
  <head>
    <meta charset="utf-8" />
    <meta name="viewport" content="width=device-width, initial-scale=1" />
    <title>ADB WiFi Startup Setup</title>
    <style>
      body { font-family: Inter, Segoe UI, Roboto, Arial, sans-serif; background:#0f172a; color:#e2e8f0; margin:0; }
      .wrap { max-width: 860px; margin: 24px auto; padding: 24px; }
      .card { background:#111827; border:1px solid #1f2937; border-radius:16px; padding:20px; }
      .toolbar { display:flex; justify-content:flex-end; margin-bottom:8px; }
      .lang-select { background:#0b1220; color:#e2e8f0; border:1px solid #334155; border-radius:8px; padding:8px 10px; }
      .qr { display:block; margin:16px auto; width:360px; height:360px; background:white; padding:12px; border-radius:12px; }
      .hint { color:#94a3b8; line-height:1.5; }
      .method { border-radius:12px; border:1px solid #334155; padding:14px; margin-top:12px; }
      .method-qr { background:rgba(30, 64, 175, 0.12); border-color:#3b82f6; }
      .method-manual { background:rgba(15, 118, 110, 0.12); border-color:#14b8a6; }
      .method-title { margin:0 0 8px; font-size:16px; font-weight:700; }
      .or-wrap { display:flex; justify-content:center; align-items:center; margin:12px 0; }
      .or-badge { background:#7c3aed; color:#ede9fe; border-radius:999px; font-size:12px; font-weight:800; padding:5px 10px; letter-spacing:0.04em; }
      .grid { display:grid; grid-template-columns: 1fr 1fr; gap:12px; margin-top:12px; }
      .field { display:flex; flex-direction:column; gap:6px; }
      .field label { color:#cbd5e1; font-size:13px; }
      .field input { background:#0b1220; color:#e2e8f0; border:1px solid #334155; border-radius:8px; padding:10px; outline:none; }
      .field input:focus { border-color:#38bdf8; }
      .field-full { grid-column: 1 / -1; }
      .actions { display:flex; gap:10px; margin-top:14px; }
      button { background:#2563eb; color:white; border:0; border-radius:8px; padding:10px 14px; cursor:pointer; font-weight:600; }
      button:hover { background:#1d4ed8; }
      .status { margin-top:10px; color:#86efac; min-height:20px; }
      .diag { margin-top:16px; border:1px solid #334155; border-radius:12px; padding:12px; background:#020617; }
      .diag-head { display:flex; flex-wrap:wrap; gap:8px 12px; align-items:center; margin-bottom:8px; }
      .badge { display:inline-block; padding:2px 8px; border-radius:999px; font-size:12px; font-weight:700; }
      .badge.info { background:#1e3a8a; color:#bfdbfe; }
      .badge.warn { background:#78350f; color:#fde68a; }
      .badge.error { background:#7f1d1d; color:#fecaca; }
      .kv { color:#93c5fd; font-size:12px; }
      .diag-log { margin:0; background:#000; color:#c7f9cc; padding:10px; border-radius:8px; min-height:180px; max-height:280px; overflow:auto; font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace; font-size:12px; white-space:pre-wrap; }
      code { background:#0b1220; color:#d1fae5; padding:2px 6px; border-radius:6px; }
      @media (max-width: 720px) { .grid { grid-template-columns: 1fr; } }
    </style>
  </head>
  <body>
    <div class="wrap">
      <div class="card">
        <div class="toolbar">
          <select id="localeSelect" class="lang-select" aria-label="Language">
            <option value="pl">Polski</option>
            <option value="en">English</option>
            <option value="de">Deutsch</option>
            <option value="fr">Français</option>
            <option value="ru">Русский</option>
            <option value="es">Español</option>
          </select>
        </div>

        <h2 id="titleMain">Android Wireless Debugging — Startup Setup</h2>
        <p class="hint" id="hintMain">Masz dwie opcje: <strong>zeskanuj QR</strong> albo od razu wpisz ręcznie dane poniżej i kliknij „Użyj ręcznych wartości”.</p>
        <p class="hint" id="hintManualFallback">Jeśli telefon długo pokazuje „Paruję urządzenie...”, użyj ręcznych pól poniżej (Pairing IP/Port/Code + Connect IP/Port).</p>

        <div class="method method-qr">
          <h3 class="method-title" id="qrMethodTitle">Metoda QR</h3>
          <img class="qr" src="${qrImageDataUrl}" alt="ADB WiFi Pairing QR" />
          <p class="hint"><span id="serviceNameLabel">Service name (QR):</span> <code>${escapeHtml(qrPayload.serviceName)}</code></p>
        </div>

        <div class="or-wrap">
          <span class="or-badge" id="orLabel">LUB</span>
        </div>

        <div class="method method-manual">
          <h3 class="method-title" id="manualMethodTitle">Metoda ręczna</h3>

          <div class="grid">
            <div class="field">
              <label for="pairingIp" id="labelPairingIp">Pairing IP</label>
              <input id="pairingIp" placeholder="np. 192.168.1.17" />
            </div>
            <div class="field">
              <label for="pairingPort" id="labelPairingPort">Pairing Port</label>
              <input id="pairingPort" placeholder="np. 39483" />
            </div>
            <div class="field field-full">
              <label for="pairingCode" id="labelPairingCode">Pairing Code</label>
              <input id="pairingCode" placeholder="np. 466476" />
            </div>
            <div class="field">
              <label for="connectIp" id="labelConnectIp">Connect IP</label>
              <input id="connectIp" placeholder="np. 192.168.1.17" />
            </div>
            <div class="field">
              <label for="connectPort" id="labelConnectPort">Connect Port</label>
              <input id="connectPort" placeholder="np. 41103" />
            </div>
          </div>

          <div class="actions">
            <button id="manualSubmit">Użyj ręcznych wartości</button>
          </div>
        </div>

        <p id="manualStatus" class="status"></p>

        <div class="diag">
          <div class="diag-head">
            <strong id="diagHeader">Diagnostyka procesu łączenia</strong>
            <span id="diagLevel" class="badge info">INFO</span>
            <span class="kv">Faza: <span id="diagPhase">init</span></span>
            <span class="kv">Czas: <span id="diagElapsed">0s</span></span>
            <span class="kv">Timeout: <span id="diagTimeout">${Math.round(setupTimeoutMs / 1000)}s</span></span>
          </div>
          <div id="diagStatusText" class="hint" style="margin-bottom:8px;">Inicjalizacja...</div>
          <pre id="diagConsole" class="diag-log">[INFO] Oczekiwanie na status...</pre>
        </div>
      </div>
    </div>
    <script>
      var I18N = {
        pl: {
          titleMain: 'Android Wireless Debugging — Startup Setup',
          hintMain: 'Masz dwie opcje: zeskanuj QR albo wpisz ręcznie dane poniżej i kliknij „Użyj ręcznych wartości”.',
          hintManualFallback: 'Jeśli telefon długo pokazuje „Paruję urządzenie...”, użyj ręcznych pól poniżej (Pairing IP/Port/Code + Connect IP/Port).',
          qrMethodTitle: 'Metoda QR',
          manualMethodTitle: 'Metoda ręczna',
          serviceNameLabel: 'Service name (QR):',
          orLabel: 'LUB',
          labelPairingIp: 'Pairing IP',
          labelPairingPort: 'Pairing Port',
          labelPairingCode: 'Pairing Code',
          labelConnectIp: 'Connect IP',
          labelConnectPort: 'Connect Port',
          manualSubmit: 'Użyj ręcznych wartości',
          diagHeader: 'Diagnostyka procesu łączenia',
          diagInit: 'Inicjalizacja...',
          diagScriptStart: 'Uruchomiono skrypt diagnostyczny, łączę z /status...',
          manualSaved: 'Dane ręczne przyjęte. Wracam do serwera...',
          manualSaveError: 'Błąd zapisu danych ręcznych.',
          diagReadError: 'Błąd odczytu statusu diagnostycznego: '
        },
        en: {
          titleMain: 'Android Wireless Debugging — Startup Setup',
          hintMain: 'You have two options: scan QR or enter values manually below and click “Use manual values”.',
          hintManualFallback: 'If the phone stays on “Pairing device...”, use manual fields below (Pairing IP/Port/Code + Connect IP/Port).',
          qrMethodTitle: 'QR method',
          manualMethodTitle: 'Manual method',
          serviceNameLabel: 'Service name (QR):',
          orLabel: 'OR',
          labelPairingIp: 'Pairing IP',
          labelPairingPort: 'Pairing Port',
          labelPairingCode: 'Pairing Code',
          labelConnectIp: 'Connect IP',
          labelConnectPort: 'Connect Port',
          manualSubmit: 'Use manual values',
          diagHeader: 'Connection diagnostics',
          diagInit: 'Initialization...',
          diagScriptStart: 'Diagnostics script started, connecting to /status...',
          manualSaved: 'Manual values accepted. Returning to server...',
          manualSaveError: 'Failed to save manual values.',
          diagReadError: 'Failed to read diagnostics status: '
        },
        de: {
          titleMain: 'Android Wireless Debugging — Startup Setup',
          hintMain: 'Sie haben zwei Optionen: QR scannen oder Werte unten manuell eingeben und auf „Manuelle Werte verwenden“ klicken.',
          hintManualFallback: 'Wenn das Telefon lange „Gerät wird gekoppelt...“ anzeigt, verwenden Sie die manuellen Felder unten.',
          qrMethodTitle: 'QR-Methode',
          manualMethodTitle: 'Manuelle Methode',
          serviceNameLabel: 'Dienstname (QR):',
          orLabel: 'ODER',
          labelPairingIp: 'Pairing-IP',
          labelPairingPort: 'Pairing-Port',
          labelPairingCode: 'Pairing-Code',
          labelConnectIp: 'Connect-IP',
          labelConnectPort: 'Connect-Port',
          manualSubmit: 'Manuelle Werte verwenden',
          diagHeader: 'Verbindungsdiagnose',
          diagInit: 'Initialisierung...',
          diagScriptStart: 'Diagnose-Skript gestartet, Verbindung zu /status...',
          manualSaved: 'Manuelle Werte übernommen. Zurück zum Server...',
          manualSaveError: 'Manuelle Werte konnten nicht gespeichert werden.',
          diagReadError: 'Fehler beim Lesen des Diagnose-Status: '
        },
        fr: {
          titleMain: 'Android Wireless Debugging — Startup Setup',
          hintMain: 'Vous avez deux options : scanner le QR ou saisir les valeurs manuellement ci-dessous puis cliquer sur « Utiliser les valeurs manuelles ».',
          hintManualFallback: 'Si le téléphone reste sur « Appairage de l\'appareil... », utilisez les champs manuels ci-dessous.',
          qrMethodTitle: 'Méthode QR',
          manualMethodTitle: 'Méthode manuelle',
          serviceNameLabel: 'Nom du service (QR) :',
          orLabel: 'OU',
          labelPairingIp: 'IP Pairing',
          labelPairingPort: 'Port Pairing',
          labelPairingCode: 'Code Pairing',
          labelConnectIp: 'IP Connect',
          labelConnectPort: 'Port Connect',
          manualSubmit: 'Utiliser les valeurs manuelles',
          diagHeader: 'Diagnostic de connexion',
          diagInit: 'Initialisation...',
          diagScriptStart: 'Script de diagnostic démarré, connexion à /status...',
          manualSaved: 'Valeurs manuelles acceptées. Retour au serveur...',
          manualSaveError: 'Échec de l\'enregistrement des valeurs manuelles.',
          diagReadError: 'Échec de lecture du statut diagnostic : '
        },
        ru: {
          titleMain: 'Android Wireless Debugging — Startup Setup',
          hintMain: 'Есть два варианта: сканировать QR или вручную ввести данные ниже и нажать «Использовать ручные значения».',
          hintManualFallback: 'Если телефон долго показывает «Сопряжение устройства...», используйте ручные поля ниже.',
          qrMethodTitle: 'Метод QR',
          manualMethodTitle: 'Ручной метод',
          serviceNameLabel: 'Имя сервиса (QR):',
          orLabel: 'ИЛИ',
          labelPairingIp: 'Pairing IP',
          labelPairingPort: 'Pairing Port',
          labelPairingCode: 'Pairing Code',
          labelConnectIp: 'Connect IP',
          labelConnectPort: 'Connect Port',
          manualSubmit: 'Использовать ручные значения',
          diagHeader: 'Диагностика подключения',
          diagInit: 'Инициализация...',
          diagScriptStart: 'Скрипт диагностики запущен, подключение к /status...',
          manualSaved: 'Ручные значения приняты. Возврат к серверу...',
          manualSaveError: 'Не удалось сохранить ручные значения.',
          diagReadError: 'Ошибка чтения статуса диагностики: '
        },
        es: {
          titleMain: 'Android Wireless Debugging — Startup Setup',
          hintMain: 'Tienes dos opciones: escanear QR o introducir los valores manualmente abajo y pulsar «Usar valores manuales».',
          hintManualFallback: 'Si el teléfono se queda en «Emparejando dispositivo...», usa los campos manuales de abajo.',
          qrMethodTitle: 'Método QR',
          manualMethodTitle: 'Método manual',
          serviceNameLabel: 'Nombre del servicio (QR):',
          orLabel: 'O',
          labelPairingIp: 'IP de pairing',
          labelPairingPort: 'Puerto de pairing',
          labelPairingCode: 'Código de pairing',
          labelConnectIp: 'IP de conexión',
          labelConnectPort: 'Puerto de conexión',
          manualSubmit: 'Usar valores manuales',
          diagHeader: 'Diagnóstico de conexión',
          diagInit: 'Inicialización...',
          diagScriptStart: 'Script de diagnóstico iniciado, conectando con /status...',
          manualSaved: 'Valores manuales aceptados. Volviendo al servidor...',
          manualSaveError: 'No se pudieron guardar los valores manuales.',
          diagReadError: 'Error al leer estado de diagnóstico: '
        }
      };

      function detectLocale() {
        var supported = ['pl', 'en', 'de', 'fr', 'ru', 'es'];
        var langs = [];
        if (Array.isArray(navigator.languages)) langs = navigator.languages.slice();
        if (navigator.language) langs.push(navigator.language);

        for (var i = 0; i < langs.length; i++) {
          var normalized = String(langs[i] || '').toLowerCase();
          if (!normalized) continue;
          var shortCode = normalized.split('-')[0];
          if (supported.indexOf(shortCode) !== -1) return shortCode;
        }
        return 'en';
      }

      var activeLocale = detectLocale();
      var localeSelectEl = document.getElementById('localeSelect');

      function tr(key) {
        var table = I18N[activeLocale] || I18N.en;
        return table[key] || I18N.en[key] || key;
      }

      function setText(id, key) {
        var el = document.getElementById(id);
        if (el) el.textContent = tr(key);
      }

      function applyLocale(locale) {
        if (!I18N[locale]) locale = 'en';
        activeLocale = locale;
        document.documentElement.lang = locale;

        setText('titleMain', 'titleMain');
        setText('hintMain', 'hintMain');
        setText('hintManualFallback', 'hintManualFallback');
        setText('qrMethodTitle', 'qrMethodTitle');
        setText('manualMethodTitle', 'manualMethodTitle');
        setText('serviceNameLabel', 'serviceNameLabel');
        setText('orLabel', 'orLabel');
        setText('labelPairingIp', 'labelPairingIp');
        setText('labelPairingPort', 'labelPairingPort');
        setText('labelPairingCode', 'labelPairingCode');
        setText('labelConnectIp', 'labelConnectIp');
        setText('labelConnectPort', 'labelConnectPort');
        setText('manualSubmit', 'manualSubmit');
        setText('diagHeader', 'diagHeader');

        var pairingIpInput = document.getElementById('pairingIp');
        var pairingPortInput = document.getElementById('pairingPort');
        var pairingCodeInput = document.getElementById('pairingCode');
        var connectIpInput = document.getElementById('connectIp');
        var connectPortInput = document.getElementById('connectPort');

        if (pairingIpInput) pairingIpInput.setAttribute('placeholder', 'e.g. 192.168.1.17');
        if (pairingPortInput) pairingPortInput.setAttribute('placeholder', 'e.g. 39483');
        if (pairingCodeInput) pairingCodeInput.setAttribute('placeholder', 'e.g. 466476');
        if (connectIpInput) connectIpInput.setAttribute('placeholder', 'e.g. 192.168.1.17');
        if (connectPortInput) connectPortInput.setAttribute('placeholder', 'e.g. 41103');

        if (locale === 'pl') {
          if (pairingIpInput) pairingIpInput.setAttribute('placeholder', 'np. 192.168.1.17');
          if (pairingPortInput) pairingPortInput.setAttribute('placeholder', 'np. 39483');
          if (pairingCodeInput) pairingCodeInput.setAttribute('placeholder', 'np. 466476');
          if (connectIpInput) connectIpInput.setAttribute('placeholder', 'np. 192.168.1.17');
          if (connectPortInput) connectPortInput.setAttribute('placeholder', 'np. 41103');
        }

        var st = document.getElementById('diagStatusText');
        if (st && (!st.textContent || st.textContent === 'Inicjalizacja...')) {
          st.textContent = tr('diagInit');
        }

        if (localeSelectEl && localeSelectEl.value !== locale) {
          localeSelectEl.value = locale;
        }
      }

      if (localeSelectEl) {
        localeSelectEl.value = activeLocale;
        localeSelectEl.addEventListener('change', function () {
          applyLocale(localeSelectEl.value || 'en');
        });
      }

      applyLocale(activeLocale);

      var submitBtn = document.getElementById('manualSubmit');
      var statusEl = document.getElementById('manualStatus');
      var diagLevelEl = document.getElementById('diagLevel');
      var diagPhaseEl = document.getElementById('diagPhase');
      var diagElapsedEl = document.getElementById('diagElapsed');
      var diagStatusTextEl = document.getElementById('diagStatusText');
      var diagConsoleEl = document.getElementById('diagConsole');
      var lastLogSize = 0;

      if (diagStatusTextEl) {
        diagStatusTextEl.textContent = tr('diagScriptStart');
      }

      window.addEventListener('error', function (event) {
        if (!diagConsoleEl) return;
        var now = new Date().toISOString();
        var msg = (event && event.message) ? event.message : 'Unknown script error';
        diagConsoleEl.textContent = diagConsoleEl.textContent + '\n[' + now + '] [ERROR] JS: ' + msg;
        diagConsoleEl.scrollTop = diagConsoleEl.scrollHeight;
      });

      function renderDiagnostics(data) {
        if (!data) return;

        var level = (data.statusLevel || 'info').toLowerCase();
        var levelLabel = level.toUpperCase();
        if (diagLevelEl) {
          diagLevelEl.textContent = levelLabel;
          diagLevelEl.className = 'badge ' + (level === 'warn' || level === 'error' ? level : 'info');
        }
        if (diagPhaseEl) {
          diagPhaseEl.textContent = String(data.phase || 'unknown');
        }
        if (diagElapsedEl) {
          var elapsedMs = Number(data.elapsedMs || 0);
          diagElapsedEl.textContent = Math.max(0, Math.round(elapsedMs / 1000)) + 's';
        }
        if (diagStatusTextEl) {
          diagStatusTextEl.textContent = String(data.statusMessage || '');
        }

        if (diagConsoleEl && Array.isArray(data.logs)) {
          var joined = data.logs.join('\n');
          diagConsoleEl.textContent = joined || '[INFO] Brak logów.';

          if (data.logs.length !== lastLogSize) {
            diagConsoleEl.scrollTop = diagConsoleEl.scrollHeight;
            lastLogSize = data.logs.length;
          }
        }
      }

      async function pollDiagnostics() {
        try {
          var response = await fetch('/status?t=' + Date.now(), { cache: 'no-store' });
          if (!response.ok) {
            throw new Error('HTTP ' + response.status);
          }
          var data = await response.json();
          renderDiagnostics(data);
        } catch (err) {
          var message = (err && err.message) ? err.message : String(err || 'unknown error');
          if (diagStatusTextEl) {
            diagStatusTextEl.textContent = 'Błąd odczytu statusu diagnostycznego: ' + message;
          }

          if (diagConsoleEl) {
            var now = new Date().toISOString();
            diagConsoleEl.textContent = diagConsoleEl.textContent + '\n[' + now + '] [ERROR] Polling /status failed: ' + message;
            diagConsoleEl.scrollTop = diagConsoleEl.scrollHeight;
          }
        }
      }

      pollDiagnostics();
      setInterval(pollDiagnostics, 1000);

      if (submitBtn) {
        submitBtn.addEventListener('click', async function () {
          var payload = {
            pairingIp: (document.getElementById('pairingIp') || {}).value || '',
            pairingPort: (document.getElementById('pairingPort') || {}).value || '',
            pairingCode: (document.getElementById('pairingCode') || {}).value || '',
            connectIp: (document.getElementById('connectIp') || {}).value || '',
            connectPort: (document.getElementById('connectPort') || {}).value || ''
          };

          try {
            var response = await fetch('/manual-config', {
              method: 'POST',
              headers: { 'Content-Type': 'application/json' },
              body: JSON.stringify(payload)
            });

            var data = await response.json();
            if (!response.ok || !data.success) {
              throw new Error(data.error || 'Nie udało się zapisać danych ręcznych.');
            }

            if (statusEl) {
              statusEl.style.color = '#86efac';
              statusEl.textContent = tr('manualSaved');
            }
          } catch (err) {
            if (statusEl) {
              statusEl.style.color = '#fca5a5';
              statusEl.textContent = (err && err.message) || tr('manualSaveError');
            }
          }
        });
      }
    </script>
  </body>
</html>`;

        res.writeHead(200, { 'Content-Type': 'text/html; charset=utf-8' });
        res.end(htmlContent);
        return;
      }

      if (req.method === 'POST' && (pathname === '/manual-config' || pathname === '/manual-config/')) {
        let body = '';
        req.on('data', (chunk) => {
          body += chunk.toString();
        });

        req.on('end', () => {
          try {
            const parsed = JSON.parse(body) as {
              pairingIp?: string;
              pairingPort?: string;
              pairingCode?: string;
              connectIp?: string;
              connectPort?: string;
            };

            const pairingIp = parsed.pairingIp?.trim();
            const pairingPort = parsed.pairingPort?.trim();
            const pairingCode = parsed.pairingCode?.trim();
            const connectIp = parsed.connectIp?.trim();
            const connectPort = parsed.connectPort?.trim();

            const manualConfig: StartupWifiConfig = {
              pairingAddress: composeAddress(pairingIp, pairingPort),
              pairingCode: pairingCode || undefined,
              connectAddress: composeAddress(connectIp, connectPort)
            };

            if (!manualConfig.pairingAddress && !manualConfig.connectAddress) {
              res.writeHead(400, { 'Content-Type': 'application/json; charset=utf-8' });
              res.end(JSON.stringify({ success: false, error: 'Podaj pairing IP/port lub connect IP/port.' }));
              return;
            }

            resolvedManualConfig = manualConfig;
            pushDiagnostic('info', `Manual config submitted. pairingAddress=${manualConfig.pairingAddress || '-'} connectAddress=${manualConfig.connectAddress || '-'}`);
            manualResolve?.(manualConfig);
            res.writeHead(200, { 'Content-Type': 'application/json; charset=utf-8' });
            res.end(JSON.stringify({ success: true }));
          } catch {
            res.writeHead(400, { 'Content-Type': 'application/json; charset=utf-8' });
            res.end(JSON.stringify({ success: false, error: 'Niepoprawny JSON.' }));
          }
        });

        return;
      }

      if (req.method === 'GET' && (pathname === '/status' || pathname === '/status/')) {
        const elapsedMs = Date.now() - setupStartedAt;
        res.writeHead(200, { 'Content-Type': 'application/json; charset=utf-8', 'Cache-Control': 'no-store' });
        res.end(
          JSON.stringify({
            phase: setupPhase,
            statusLevel: setupStatusLevel,
            statusMessage: setupStatusMessage,
            elapsedMs,
            timeoutMs: setupTimeoutMs,
            logs: diagnosticsLog
          })
        );
        return;
      }

      res.writeHead(404, { 'Content-Type': 'text/plain; charset=utf-8' });
      res.end('Not found');
    });

    const localPort = await new Promise<number>((resolve, reject) => {
      setupServer.once('error', reject);
      setupServer.listen(0, '127.0.0.1', () => {
        const address = setupServer.address();
        if (!address || typeof address === 'string') {
          reject(new Error('Could not determine startup setup server port'));
          return;
        }
        resolve(address.port);
      });
    });

    const setupUrl = `http://127.0.0.1:${localPort}/`;
    const opened = await openUrlInBrowser(setupUrl);

    if (opened) {
      pushDiagnostic('info', `Opened startup WiFi setup in browser: ${setupUrl}`);
    } else {
      pushDiagnostic('warn', `Could not auto-open browser. Open manually: ${setupUrl}`);
    }

    updateSetupStatus('waiting-choice', 'info', `Czekam na wybór: skan QR albo ręczne pola (timeout: ${Math.round(setupTimeoutMs / 1000)}s).`);

    type SetupChoice =
      | { kind: 'manual'; config: StartupWifiConfig }
      | { kind: 'qr-success'; config: StartupWifiConfig }
      | { kind: 'qr-failed'; reason: string }
      | { kind: 'timeout' };

    const setupDeadline = Date.now() + setupTimeoutMs;
    const remainingMs = (): number => Math.max(0, setupDeadline - Date.now());

    const manualChoicePromise: Promise<SetupChoice> = manualConfigPromise.then((config) => ({
      kind: 'manual',
      config
    }));

    const qrPairingPromise: Promise<SetupChoice> = (async () => {
      const pairingDiscoveryTimeoutMs = Math.min(120000, setupTimeoutMs);
      updateSetupStatus('discovering-pairing-endpoint', 'info', `Skanuję mDNS dla usługi QR: ${qrPayload.serviceName}`);
      const pairingEndpoint = await adbClient.discoverWifiPairingEndpointByServiceName(
        qrPayload.serviceName,
        pairingDiscoveryTimeoutMs,
        1000
      );

      if (!pairingEndpoint) {
        return {
          kind: 'qr-failed',
          reason: `Nie wykryto endpointu QR pairing (${qrPayload.serviceName}) w ${Math.round(pairingDiscoveryTimeoutMs / 1000)}s.`
        };
      }

      if (resolvedManualConfig) {
        return {
          kind: 'qr-failed',
          reason: 'Ręczne wartości zostały już podane.'
        };
      }

      updateSetupStatus('pairing', 'info', `Wykryto endpoint parowania: ${pairingEndpoint}. Uruchamiam adb pair...`);
      const pairResult = await adbClient.pairWifi(pairingEndpoint, qrPayload.password);

      if (!pairResult.success) {
        return {
          kind: 'qr-failed',
          reason: `QR pairing failed: ${pairResult.error || 'unknown error'}`
        };
      }

      pushDiagnostic('info', `QR pairing successful: ${pairResult.output || 'OK'}`);
      const host = extractHost(pairingEndpoint);
      updateSetupStatus('discovering-connect-endpoint', 'info', `Szukam endpointu _adb-tls-connect dla hosta ${host}...`);
      const connectAddress = (await adbClient.discoverWifiConnectEndpoint(host)) || undefined;

      if (connectAddress) {
        pushDiagnostic('info', `Auto-discovered connect endpoint after QR pairing: ${connectAddress}`);
      } else {
        pushDiagnostic('warn', 'Could not auto-discover connect endpoint after QR pairing.');
      }

      return {
        kind: 'qr-success',
        config: {
          pairingAddress: pairingEndpoint,
          pairingCode: qrPayload.password,
          connectAddress,
          alreadyPaired: true
        }
      };
    })();

    const waitForTimeout = (ms: number): Promise<SetupChoice> =>
      new Promise((resolve) => {
        setTimeout(() => resolve({ kind: 'timeout' }), ms);
      });

    let chosenConfig: StartupWifiConfig | null = null;
    const firstChoice = await Promise.race([manualChoicePromise, qrPairingPromise, waitForTimeout(remainingMs())]);

    if (firstChoice.kind === 'manual') {
      updateSetupStatus('completed', 'info', 'Przyjęto ręczne wartości WiFi z formularza.');
      chosenConfig = firstChoice.config;
    } else if (firstChoice.kind === 'qr-success') {
      updateSetupStatus('completed', 'info', 'Parowanie QR zakończone sukcesem.');
      chosenConfig = firstChoice.config;
    } else if (firstChoice.kind === 'qr-failed') {
      updateSetupStatus('waiting-manual-fallback', 'warn', `${firstChoice.reason} Przejdź na ręczne pola.`);
      pushDiagnostic('info', 'Fallback: use manual fields in setup page (Pairing IP/Port/Code + Connect IP/Port).');

      const secondChoice = await Promise.race([manualChoicePromise, waitForTimeout(remainingMs())]);
      if (secondChoice.kind === 'manual') {
        updateSetupStatus('completed', 'info', 'Przyjęto ręczne wartości WiFi z formularza.');
        chosenConfig = secondChoice.config;
      }
    }

    setupServer.close();

    if (!chosenConfig) {
      updateSetupStatus('timeout', 'warn', `Setup timed out after ${Math.round(setupTimeoutMs / 1000)}s. Skipping WiFi setup for this startup.`);
      return null;
    }

    return chosenConfig;
  } catch (error: unknown) {
    const err = error as { message?: string };
    console.error(`[ERROR] QR pairing setup failed: ${err.message || 'unknown error'}`);
    return null;
  }
}

async function getStartupWifiConfig(forcePrompt: boolean, adbClient: AdbClient): Promise<StartupWifiConfig | null> {
  const cli = getCliWifiConfig();
  const cliPairingAddress = cli.pairingAddress || composeAddress(cli.pairingIp, cli.pairingPort);
  const cliConnectAddress = cli.connectAddress || composeAddress(cli.connectIp, cli.connectPort);

  if (cliPairingAddress || cli.pairingCode || cliConnectAddress) {
    return {
      pairingAddress: cliPairingAddress,
      pairingCode: cli.pairingCode,
      connectAddress: cliConnectAddress
    };
  }

  // Environment-first config for non-interactive launches.
  // Hard migration: only new granular env vars (VS Code settings / servers.json).
  const envPairingIp = process.env.ADB_WIFI_PAIRING_IP?.trim();
  const envPairingPort = process.env.ADB_WIFI_PAIRING_PORT?.trim();
  const envPairingCode = process.env.ADB_WIFI_PAIRING_CODE?.trim();
  const envConnectIp = process.env.ADB_WIFI_CONNECT_IP?.trim();
  const envConnectPort = process.env.ADB_WIFI_CONNECT_PORT?.trim();

  // Build addresses from granular IP/port env vars.
  const composedPairingAddress = composeAddress(envPairingIp, envPairingPort);
  const composedConnectAddress = composeAddress(envConnectIp, envConnectPort);

  if (!forcePrompt) {
    if (composedPairingAddress || envPairingCode || composedConnectAddress) {
      return {
        pairingAddress: composedPairingAddress,
        pairingCode: envPairingCode,
        connectAddress: composedConnectAddress
      };
    }
  }

  // Allow disabling startup prompt.
  if (process.env.ADB_WIFI_STARTUP_PROMPT === '0' || process.env.ADB_WIFI_STARTUP_PROMPT === 'false') {
    return null;
  }

  console.error('\n[SETUP] Android WiFi startup setup will open in browser (QR + manual 5 fields).');
  return runQrPairingSetup(adbClient);
}

/**
 * Initialize and verify ADB connection
 */
async function verifyAdbSetup(): Promise<void> {
  const adb = getAdbClient();
  
  // Check if ADB is installed
  const adbInstalled = await adb.verifyAdb();
  if (!adbInstalled) {
    console.error('[ERROR] ADB is not installed or not in PATH');
    console.error('Please install Android SDK and add adb to your PATH');
    process.exit(1);
  }
  
  console.error('[INFO] ADB verified');

  const forcePrompt = isForcedWifiPromptEnabled();
  if (forcePrompt) {
    console.error('[INFO] Forced WiFi setup prompt enabled (--force-wifi-prompt / --wifi-setup / ADB_WIFI_FORCE_PROMPT).');
  }

  // Optional WiFi pairing/connection bootstrap (env or interactive via /dev/tty).
  const startupWifi = await getStartupWifiConfig(forcePrompt, adb);

  if (startupWifi) {
    const { pairingAddress, pairingCode } = startupWifi;
    let connectAddress = startupWifi.connectAddress;

    if (pairingAddress && pairingCode && !startupWifi.alreadyPaired) {
      console.error(`[INFO] Pairing device via WiFi: ${pairingAddress}`);
      const pairResult = await adb.pairWifi(pairingAddress, pairingCode);

      if (pairResult.success) {
        console.error(`[INFO] Pairing successful: ${pairResult.output || 'OK'}`);

        if (!connectAddress) {
          const host = extractHost(pairingAddress);
          const discovered = await adb.discoverWifiConnectEndpoint(host);

          if (discovered) {
            connectAddress = discovered;
            console.error(`[INFO] Auto-discovered connect endpoint: ${connectAddress}`);
          } else {
            connectAddress = pairingAddress;
            console.error('[WARN] Could not auto-discover connect endpoint; using pairing endpoint as fallback.');
          }
        }
      } else {
        console.error(`[WARN] Pairing failed: ${pairResult.error || 'unknown error'}`);
      }
    }

    if (!connectAddress && pairingAddress) {
      connectAddress = pairingAddress;
    }

    if (connectAddress) {
      console.error(`[INFO] Attempting to connect to device via WiFi: ${connectAddress}`);
      const connectResult = await adb.connectWifi(connectAddress);

      if (connectResult.success) {
        console.error(`[INFO] WiFi connection established: ${connectResult.output}`);
        return;
      }

      console.error(`[WARN] WiFi connection failed: ${connectResult.error}`);
      console.error('[INFO] Falling back to USB connection...');
    }
  }
  
  // Check for connected devices (USB or already connected WiFi)
  const device = await adb.getConnectedDevice();
  if (device) {
    console.error(`[INFO] Device connected: ${device.serial} (${device.model || 'unknown model'})`);
    adb.setDevice(device.serial);
  } else {
    console.error('[WARN] No devices connected. Connect a device with USB debugging enabled or configure ADB WiFi startup values.');
  }
}

/**
 * Create and configure the MCP server
 */
function createServer(): Server {
  const server = new Server(
    {
      name: SERVER_NAME,
      version: SERVER_VERSION
    },
    {
      capabilities: {
        tools: {}
      }
    }
  );
  
  // Handle list_tools request
  server.setRequestHandler(ListToolsRequestSchema, async () => {
    const toolDefs = getToolDefinitions();
    
    return {
      tools: toolDefs.map(tool => ({
        name: tool.name,
        description: tool.description,
        inputSchema: tool.inputSchema
      }))
    };
  });
  
  // Handle call_tool request
  server.setRequestHandler(CallToolRequestSchema, async (request) => {
    const { name, arguments: args } = request.params;
    
    try {
      const result = await executeTool(name, args || {});
      
      return {
        content: [
          {
            type: 'text',
            text: JSON.stringify(result, null, 2)
          }
        ]
      };
    } catch (error: unknown) {
      const err = error as { message?: string };
      
      if (err.message?.startsWith('Unknown tool:')) {
        throw new McpError(
          ErrorCode.MethodNotFound,
          `Unknown tool: ${name}`
        );
      }
      
      throw new McpError(
        ErrorCode.InternalError,
        err.message || 'Tool execution failed'
      );
    }
  });
  
  return server;
}

/**
 * Main entry point
 */
async function main(): Promise<void> {
  console.error('='.repeat(50));
  console.error(`${SERVER_NAME} v${SERVER_VERSION}`);
  console.error('Android MCP Server with UIAutomator2 UI Automation');
  console.error('='.repeat(50));
  
  // Verify ADB setup
  await verifyAdbSetup();
  
  // List available tools
  console.error('\n[INFO] Available tools (name — what it does):');
  const availableTools = listTools();
  for (const tool of availableTools) {
    const oneLineDescription = (tool.description || '')
      .replace(/\s+/g, ' ')
      .trim();
    console.error(`  - ${tool.name} — ${oneLineDescription}`);
  }
  console.error('');
  
  // Create and start the server
  const server = createServer();
  const transport = new StdioServerTransport();
  
  console.error('[INFO] Starting MCP server on stdio...');
  
  await server.connect(transport);
  
  console.error('[INFO] Server connected and ready');
}

// Run the server
main().catch((error) => {
  console.error('[FATAL] Server error:', error);
  process.exit(1);
});
