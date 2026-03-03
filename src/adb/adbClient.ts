/**
 * ADB Client - Wrapper for Android Debug Bridge commands
 */

import { spawn, exec } from 'child_process';
import { promisify } from 'util';
import * as path from 'path';
import * as os from 'os';
import { randomBytes } from 'crypto';

const execAsync = promisify(exec);

export interface AdbDevice {
  serial: string;
  state: string;
  product?: string;
  model?: string;
  device?: string;
}

export interface AdbResult {
  success: boolean;
  output?: string;
  error?: string;
}

export interface MdnsService {
  name: string;
  type: string;
  endpoint: string;
}

export interface WifiQrPairingPayload {
  serviceName: string;
  password: string;
  qrPayload: string;
}

export class AdbClient {
  private deviceSerial?: string;

  constructor(deviceSerial?: string) {
    this.deviceSerial = deviceSerial;
  }

  /**
   * Generate payload used by Android Wireless Debugging QR pairing
   */
  createWifiQrPairingPayload(): WifiQrPairingPayload {
    const alphabet = 'ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz23456789!@#$%^&*()-_=+[]{}';
    const randomToken = this.randomFromAlphabet(10, alphabet);
    const password = this.randomFromAlphabet(12, alphabet);
    const serviceName = `studio-${randomToken}`;
    const qrPayload = `WIFI:T:ADB;S:${serviceName};P:${password};;`;

    return {
      serviceName,
      password,
      qrPayload
    };
  }

  private randomFromAlphabet(length: number, alphabet: string): string {
    const bytes = randomBytes(length);
    let output = '';

    for (let i = 0; i < length; i++) {
      output += alphabet[bytes[i] % alphabet.length];
    }

    return output;
  }

  /**
   * Wait for a specific mdns pairing service name and return its endpoint
   */
  async discoverWifiPairingEndpointByServiceName(
    serviceName: string,
    timeoutMs = 120000,
    pollIntervalMs = 1000
  ): Promise<string | null> {
    const startedAt = Date.now();

    while (Date.now() - startedAt < timeoutMs) {
      const services = await this.listMdnsServices();
      const matched = services.find(
        (service) =>
          service.type === '_adb-tls-pairing._tcp' &&
          service.name.trim() === serviceName &&
          !!service.endpoint
      );

      if (matched) {
        return matched.endpoint;
      }

      await new Promise((resolve) => setTimeout(resolve, pollIntervalMs));
    }

    return null;
  }

  /**
   * Set the target device serial
   */
  setDevice(serial: string): void {
    this.deviceSerial = serial;
  }

  /**
   * Get the device flag for ADB commands
   */
  private getDeviceFlag(): string[] {
    return this.deviceSerial ? ['-s', this.deviceSerial] : [];
  }

  /**
   * Resolve target device for commands that require a single device context.
   *
   * Rules:
   * - If serial is already set: use it.
   * - If exactly one connected device exists: auto-select it.
   * - If no connected device: return an explicit error.
   * - If multiple connected devices and no serial: return an explicit error with discovered serials.
   */
  private async ensureTargetDevice(): Promise<AdbResult | null> {
    if (this.deviceSerial) {
      return null;
    }

    try {
      const devices = await this.listDevices();
      const connected = devices.filter((d) => d.state === 'device');

      if (connected.length === 1) {
        this.deviceSerial = connected[0].serial;
        return null;
      }

      if (connected.length === 0) {
        const known = devices.length > 0
          ? ` Detected (non-ready) devices: ${devices.map((d) => `${d.serial}(${d.state})`).join(', ')}`
          : '';
        return {
          success: false,
          error: `No connected Android device in state 'device'.${known}`
        };
      }

      const firstSerial = connected[0]?.serial;
      const example = firstSerial
        ? ` Example: { "serial": "${firstSerial}" }`
        : '';

      return {
        success: false,
        error: `Multiple connected Android devices detected (${connected.map((d) => d.serial).join(', ')}). Provide 'serial' in tool input.${example}`
      };
    } catch (error: unknown) {
      const err = error as { message?: string };
      return {
        success: false,
        error: err.message || 'Failed to resolve target Android device'
      };
    }
  }

  /**
   * Check if ADB is installed and accessible
   */
  async verifyAdb(): Promise<boolean> {
    try {
      await execAsync('adb version');
      return true;
    } catch {
      return false;
    }
  }

  /**
   * Get installed ADB version string
   */
  async getAdbVersion(): Promise<AdbResult> {
    try {
      const { stdout, stderr } = await execAsync('adb version');
      const combined = `${stdout}\n${stderr}`.trim();
      const firstLine = combined.split(/\r?\n/).find((line) => /android debug bridge version/i.test(line))?.trim();
      return {
        success: true,
        output: firstLine || combined || 'adb version'
      };
    } catch (error: unknown) {
      const err = error as { message?: string };
      return {
        success: false,
        error: err.message || 'Failed to read adb version'
      };
    }
  }

  /**
   * Ensure ADB server is running
   */
  async startServer(): Promise<AdbResult> {
    try {
      const { stdout, stderr } = await execAsync('adb start-server');
      return {
        success: true,
        output: stdout.trim() || 'ADB server started',
        error: stderr.trim() || undefined
      };
    } catch (error: unknown) {
      const err = error as { message?: string };
      return {
        success: false,
        error: err.message || 'Failed to start adb server'
      };
    }
  }

  /**
   * Switch transport to USB mode
   */
  async forceUsbMode(): Promise<AdbResult> {
    try {
      const { stdout, stderr } = await execAsync('adb usb');
      return {
        success: true,
        output: stdout.trim() || 'USB mode enabled',
        error: stderr.trim() || undefined
      };
    } catch (error: unknown) {
      const err = error as { message?: string };
      return {
        success: false,
        error: err.message || 'Failed to switch adb to USB mode'
      };
    }
  }

  /**
   * Wait until at least one device becomes available to ADB
   */
  async waitForDevice(timeoutMs = 30000): Promise<AdbResult> {
    try {
      const { stdout, stderr } = await execAsync('adb wait-for-device', { timeout: timeoutMs });
      return {
        success: true,
        output: stdout.trim() || 'Device detected',
        error: stderr.trim() || undefined
      };
    } catch (error: unknown) {
      const err = error as { message?: string; killed?: boolean };
      return {
        success: false,
        error: err.killed
          ? `Timed out waiting for USB device after ${timeoutMs}ms`
          : (err.message || 'Failed while waiting for USB device')
      };
    }
  }

  /**
   * Connect to a device via ADB WiFi
   */
  async connectWifi(ipAddress: string, timeoutMs = 5000): Promise<AdbResult> {
    try {
      const { stdout, stderr } = await execAsync(`adb connect ${ipAddress}`, {
        timeout: timeoutMs
      });
      const output = stdout.trim();
      const success = output.includes('connected') || output.includes('already connected');
      
      if (success) {
        // Set this device as the current device
        this.setDevice(ipAddress);
      }
      
      return {
        success,
        output,
        error: stderr.trim() || (!success ? 'Connection failed' : undefined)
      };
    } catch (error: unknown) {
      const err = error as { message?: string; killed?: boolean; signal?: string };
      return {
        success: false,
        error: err.killed
          ? `WiFi connection timeout after ${timeoutMs}ms`
          : (err.message || 'WiFi connection failed')
      };
    }
  }

  /**
   * Pair with a device via ADB Wireless Debugging pairing code
   */
  async pairWifi(ipAddress: string, pairingCode: string): Promise<AdbResult> {
    return new Promise((resolve) => {
      const child = spawn('adb', ['pair', ipAddress, pairingCode], {
        stdio: ['ignore', 'pipe', 'pipe']
      });

      let stdout = '';
      let stderr = '';

      child.stdout.on('data', (data: Buffer) => {
        stdout += data.toString();
      });

      child.stderr.on('data', (data: Buffer) => {
        stderr += data.toString();
      });

      child.on('error', (error: Error) => {
        resolve({
          success: false,
          error: error.message || 'Pairing failed'
        });
      });

      child.on('close', (exitCode) => {
        const output = stdout.trim();
        const err = stderr.trim();
        const success = exitCode === 0 && /Successfully paired/i.test(output);

        resolve({
          success,
          output,
          error: success ? undefined : (err || output || 'Pairing failed')
        });
      });
    });
  }

  /**
   * List mDNS-advertised ADB services
   */
  async listMdnsServices(): Promise<MdnsService[]> {
    try {
      const { stdout } = await execAsync('adb mdns services');
      const lines = stdout
        .split('\n')
        .map((line) => line.trim())
        .filter((line) => line && !line.toLowerCase().startsWith('list of discovered'));

      const services: MdnsService[] = [];
      for (const line of lines) {
        const parts = line.split(/\s+/);
        if (parts.length < 3) continue;

        const endpoint = parts[parts.length - 1];
        const type = parts[parts.length - 2];
        const name = parts.slice(0, parts.length - 2).join(' ');

        services.push({ name, type, endpoint });
      }

      return services;
    } catch {
      return [];
    }
  }

  /**
   * Discover _adb-tls-connect endpoint, optionally for specific host
   */
  async discoverWifiConnectEndpoint(host?: string): Promise<string | null> {
    const services = await this.listMdnsServices();
    const connectServices = services.filter((s) => s.type === '_adb-tls-connect._tcp');

    if (host) {
      const matched = connectServices.find((s) => s.endpoint.startsWith(`${host}:`));
      return matched?.endpoint || null;
    }

    return connectServices.length > 0 ? connectServices[0].endpoint : null;
  }

  /**
   * Disconnect from a WiFi device
   */
  async disconnectWifi(ipAddress?: string): Promise<AdbResult> {
    try {
      const target = ipAddress || this.deviceSerial || '';
      const { stdout, stderr } = await execAsync(`adb disconnect ${target}`);
      
      if (!ipAddress && this.deviceSerial) {
        this.deviceSerial = undefined;
      }
      
      return {
        success: true,
        output: stdout.trim(),
        error: stderr.trim() || undefined
      };
    } catch (error: unknown) {
      const err = error as { message?: string };
      return {
        success: false,
        error: err.message || 'Disconnect failed'
      };
    }
  }

  /**
   * List connected Android devices
   */
  async listDevices(): Promise<AdbDevice[]> {
    const { stdout } = await execAsync('adb devices -l');
    const lines = stdout.trim().split('\n').slice(1); // Skip header
    
    const devices: AdbDevice[] = [];
    for (const line of lines) {
      if (!line.trim()) continue;
      
      const parts = line.trim().split(/\s+/);
      const serial = parts[0];
      const state = parts[1];
      
      const device: AdbDevice = { serial, state };
      
      // Parse additional properties
      for (const part of parts.slice(2)) {
        const [key, value] = part.split(':');
        if (key && value) {
          (device as unknown as Record<string, string>)[key] = value;
        }
      }
      
      devices.push(device);
    }
    
    return devices;
  }

  /**
   * Get the first connected device
   */
  async getConnectedDevice(): Promise<AdbDevice | null> {
    const devices = await this.listDevices();
    const connected = devices.filter(d => d.state === 'device');
    return connected.length > 0 ? connected[0] : null;
  }

  /**
   * Execute a shell command on the device
   */
  async shell(command: string): Promise<AdbResult> {
    try {
      const target = await this.ensureTargetDevice();
      if (target) return target;

      const args = [...this.getDeviceFlag(), 'shell', command];
      const { stdout, stderr } = await execAsync(`adb ${args.join(' ')}`);
      return {
        success: true,
        output: stdout.trim(),
        error: stderr.trim() || undefined
      };
    } catch (error: unknown) {
      const err = error as { message?: string; stderr?: string };
      return {
        success: false,
        error: err.message || err.stderr || 'Unknown error'
      };
    }
  }

  /**
   * Install an APK on the device
   */
  async install(apkPath: string, options?: { reinstall?: boolean; grantPermissions?: boolean }): Promise<AdbResult> {
    try {
      const target = await this.ensureTargetDevice();
      if (target) return target;

      const flags: string[] = [];
      if (options?.reinstall) flags.push('-r');
      if (options?.grantPermissions) flags.push('-g');
      
      const args = [...this.getDeviceFlag(), 'install', ...flags, apkPath];
      const { stdout, stderr } = await execAsync(`adb ${args.join(' ')}`);
      
      return {
        success: stdout.includes('Success'),
        output: stdout.trim(),
        error: stderr.trim() || undefined
      };
    } catch (error: unknown) {
      const err = error as { message?: string };
      return {
        success: false,
        error: err.message || 'Install failed'
      };
    }
  }

  /**
   * Uninstall an application
   */
  async uninstall(packageName: string, keepData?: boolean): Promise<AdbResult> {
    try {
      const target = await this.ensureTargetDevice();
      if (target) return target;

      const flags = keepData ? ['-k'] : [];
      const args = [...this.getDeviceFlag(), 'uninstall', ...flags, packageName];
      const { stdout, stderr } = await execAsync(`adb ${args.join(' ')}`);
      
      return {
        success: stdout.includes('Success'),
        output: stdout.trim(),
        error: stderr.trim() || undefined
      };
    } catch (error: unknown) {
      const err = error as { message?: string };
      return {
        success: false,
        error: err.message || 'Uninstall failed'
      };
    }
  }

  /**
   * Push a file to the device
   */
  async push(localPath: string, remotePath: string): Promise<AdbResult> {
    try {
      const target = await this.ensureTargetDevice();
      if (target) return target;

      const args = [...this.getDeviceFlag(), 'push', localPath, remotePath];
      const { stdout, stderr } = await execAsync(`adb ${args.join(' ')}`);
      
      return {
        success: true,
        output: stdout.trim(),
        error: stderr.trim() || undefined
      };
    } catch (error: unknown) {
      const err = error as { message?: string };
      return {
        success: false,
        error: err.message || 'Push failed'
      };
    }
  }

  /**
   * Pull a file from the device
   */
  async pull(remotePath: string, localPath: string): Promise<AdbResult> {
    try {
      const target = await this.ensureTargetDevice();
      if (target) return target;

      const args = [...this.getDeviceFlag(), 'pull', remotePath, localPath];
      const { stdout, stderr } = await execAsync(`adb ${args.join(' ')}`);
      
      return {
        success: true,
        output: stdout.trim(),
        error: stderr.trim() || undefined
      };
    } catch (error: unknown) {
      const err = error as { message?: string };
      return {
        success: false,
        error: err.message || 'Pull failed'
      };
    }
  }

  /**
   * Take a screenshot and save to local path
   */
  async screenshot(localPath?: string): Promise<AdbResult & { path?: string }> {
    try {
      const remotePath = '/sdcard/screenshot.png';
      const finalLocalPath = localPath || path.join(os.tmpdir(), `screenshot_${Date.now()}.png`);
      
      // Take screenshot on device
      await this.shell(`screencap -p ${remotePath}`);
      
      // Pull to local
      const pullResult = await this.pull(remotePath, finalLocalPath);
      if (!pullResult.success) {
        return { ...pullResult, success: false };
      }
      
      // Clean up remote file
      await this.shell(`rm ${remotePath}`);
      
      return {
        success: true,
        output: `Screenshot saved to ${finalLocalPath}`,
        path: finalLocalPath
      };
    } catch (error: unknown) {
      const err = error as { message?: string };
      return {
        success: false,
        error: err.message || 'Screenshot failed'
      };
    }
  }

  /**
   * Get logcat output
   */
  async logcat(options?: { lines?: number; filter?: string; clear?: boolean }): Promise<AdbResult> {
    try {
      const target = await this.ensureTargetDevice();
      if (target) return target;

      if (options?.clear) {
        await execAsync(`adb ${this.getDeviceFlag().join(' ')} logcat -c`);
        return { success: true, output: 'Logcat cleared' };
      }
      
      const lineLimit = options?.lines || 100;
      let command = `adb ${this.getDeviceFlag().join(' ')} logcat -d -t ${lineLimit}`;
      
      if (options?.filter) {
        command += ` ${options.filter}`;
      }
      
      const { stdout, stderr } = await execAsync(command);
      
      return {
        success: true,
        output: stdout.trim(),
        error: stderr.trim() || undefined
      };
    } catch (error: unknown) {
      const err = error as { message?: string };
      return {
        success: false,
        error: err.message || 'Logcat failed'
      };
    }
  }

  /**
   * Perform tap at coordinates
   */
  async tap(x: number, y: number): Promise<AdbResult> {
    return this.shell(`input tap ${Math.round(x)} ${Math.round(y)}`);
  }

  /**
   * Perform swipe gesture
   */
  async swipe(fromX: number, fromY: number, toX: number, toY: number, durationMs?: number): Promise<AdbResult> {
    const duration = durationMs || 300;
    return this.shell(`input swipe ${Math.round(fromX)} ${Math.round(fromY)} ${Math.round(toX)} ${Math.round(toY)} ${duration}`);
  }

  /**
   * Input text (must have focus on input field)
   */
  async inputText(text: string): Promise<AdbResult> {
    // Escape special characters for shell
    const escapedText = text
      .replace(/\\/g, '\\\\')
      .replace(/"/g, '\\"')
      .replace(/\$/g, '\\$')
      .replace(/`/g, '\\`')
      .replace(/ /g, '%s'); // Spaces need special handling
    
    return this.shell(`input text "${escapedText}"`);
  }

  /**
   * Press a key event
   */
  async keyEvent(keyCode: number | string): Promise<AdbResult> {
    return this.shell(`input keyevent ${keyCode}`);
  }

  /**
   * Launch an app using monkey
   */
  async launchApp(packageName: string): Promise<AdbResult> {
    return this.shell(`monkey -p ${packageName} -c android.intent.category.LAUNCHER 1`);
  }

  /**
   * Get device screen resolution
   */
  async getScreenSize(): Promise<{ width: number; height: number } | null> {
    const result = await this.shell('wm size');
    if (!result.success || !result.output) return null;
    
    const match = result.output.match(/Physical size: (\d+)x(\d+)/);
    if (!match) return null;
    
    return {
      width: parseInt(match[1], 10),
      height: parseInt(match[2], 10)
    };
  }

  /**
   * Dump UI hierarchy to file
   */
  async dumpUiHierarchy(localPath?: string): Promise<AdbResult & { path?: string }> {
    try {
      const remotePath = '/sdcard/window_dump.xml';
      const finalLocalPath = localPath || path.join(os.tmpdir(), `ui_dump_${Date.now()}.xml`);
      
      // Dump UI hierarchy
      const dumpResult = await this.shell('uiautomator dump');
      if (!dumpResult.success && !dumpResult.output?.includes('UI hierarchy dumped')) {
        return { success: false, error: dumpResult.error || 'UI dump failed' };
      }
      
      // Pull the XML file
      const pullResult = await this.pull(remotePath, finalLocalPath);
      if (!pullResult.success) {
        return { success: false, error: pullResult.error || 'Failed to pull UI dump' };
      }
      
      // Clean up remote file
      await this.shell(`rm ${remotePath}`);
      
      return {
        success: true,
        output: `UI hierarchy saved to ${finalLocalPath}`,
        path: finalLocalPath
      };
    } catch (error: unknown) {
      const err = error as { message?: string };
      return {
        success: false,
        error: err.message || 'UI dump failed'
      };
    }
  }
}

// Singleton instance
let adbClientInstance: AdbClient | null = null;

export function getAdbClient(deviceSerial?: string): AdbClient {
  if (!adbClientInstance) {
    adbClientInstance = new AdbClient(deviceSerial);
  } else if (deviceSerial) {
    adbClientInstance.setDevice(deviceSerial);
  }
  return adbClientInstance;
}

export function createAdbClient(deviceSerial?: string): AdbClient {
  return new AdbClient(deviceSerial);
}
