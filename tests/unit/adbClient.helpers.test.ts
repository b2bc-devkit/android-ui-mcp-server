import { describe, expect, it } from 'vitest';
import {
  decodeMdnsEscapes,
  isMdnsTransportSerial,
  isRecoverablePairingError,
  normalizeAddress,
  normalizeMdnsServiceName,
  normalizeWifiDisconnectTarget,
  parseMdnsServicesFromCliOutput,
} from '../../src/adb/adbClient.js';

describe('parseMdnsServicesFromCliOutput', () => {
  it('parses space-separated mdns service lines', () => {
    const output = [
      'ADB-WIFI-1234 _adb-tls-connect._tcp. 192.168.1.5:41000',
      'ADB-WIFI-5678\t_adb-tls-pairing._tcp.\t192.168.1.6:42000',
    ].join('\n');

    const services = parseMdnsServicesFromCliOutput(output);
    expect(services).toHaveLength(2);
    expect(services[0]).toEqual({
      name: 'ADB-WIFI-1234',
      type: '_adb-tls-connect._tcp',
      endpoint: '192.168.1.5:41000',
    });
    expect(services[1].type).toBe('_adb-tls-pairing._tcp');
  });

  it('ignores lines that do not match the expected format', () => {
    const output = 'List of discovered mdns services\nsome garbage line\n';
    expect(parseMdnsServicesFromCliOutput(output)).toHaveLength(0);
  });

  it('deduplicates identical services', () => {
    const output = [
      'svc _adb-tls-connect._tcp. 1.2.3.4:5555',
      'svc _adb-tls-connect._tcp. 1.2.3.4:5555',
    ].join('\n');
    expect(parseMdnsServicesFromCliOutput(output)).toHaveLength(1);
  });

  it('returns empty array for blank input', () => {
    expect(parseMdnsServicesFromCliOutput('')).toEqual([]);
  });
});

describe('normalizeAddress', () => {
  it('appends default adb wifi port when missing', () => {
    expect(normalizeAddress('192.168.1.10')).toBe('192.168.1.10:5555');
  });

  it('leaves address unchanged when a port is already present', () => {
    expect(normalizeAddress('192.168.1.10:5000')).toBe('192.168.1.10:5000');
  });

  it('trims whitespace', () => {
    expect(normalizeAddress('  192.168.1.10  ')).toBe('192.168.1.10:5555');
  });
});

describe('isMdnsTransportSerial', () => {
  it('detects mdns pairing/connect transport serials', () => {
    expect(isMdnsTransportSerial('foo._adb-tls-connect._tcp')).toBe(true);
    expect(isMdnsTransportSerial('foo._adb-tls-pairing._tcp')).toBe(true);
  });

  it('returns false for plain ip:port serials', () => {
    expect(isMdnsTransportSerial('192.168.1.10:5555')).toBe(false);
  });
});

describe('normalizeWifiDisconnectTarget', () => {
  it('normalizes plain addresses by adding default port', () => {
    expect(normalizeWifiDisconnectTarget('192.168.1.10')).toBe('192.168.1.10:5555');
  });

  it('leaves mdns transport serials untouched', () => {
    const serial = 'foo._adb-tls-connect._tcp';
    expect(normalizeWifiDisconnectTarget(serial)).toBe(serial);
  });
});

describe('decodeMdnsEscapes', () => {
  it('decodes octal escape sequences (base 8)', () => {
    // \040 is octal for 32 decimal (space)
    expect(decodeMdnsEscapes('foo\\040bar')).toBe('foo bar');
  });

  it('decodes single-character escapes', () => {
    expect(decodeMdnsEscapes('foo\\.bar')).toBe('foo.bar');
  });
});

describe('normalizeMdnsServiceName', () => {
  it('strips a trailing pairing service-type suffix', () => {
    expect(normalizeMdnsServiceName('MyDevice._adb-tls-pairing._tcp.')).toBe('mydevice');
  });

  it('strips a trailing .local suffix', () => {
    expect(normalizeMdnsServiceName('MyDevice.local.')).toBe('mydevice');
  });

  it('lowercases and trims', () => {
    expect(normalizeMdnsServiceName('  MyDevice  ')).toBe('mydevice');
  });
});

describe('isRecoverablePairingError', () => {
  it('recognizes known recoverable pairing error messages', () => {
    expect(isRecoverablePairingError('Unable to start pairing client.')).toBe(true);
    expect(isRecoverablePairingError('Protocol fault (no status)')).toBe(true);
    expect(isRecoverablePairingError("Couldn't read status message")).toBe(true);
    expect(isRecoverablePairingError('Failed to start pairing')).toBe(true);
  });

  it('returns false for unrelated errors', () => {
    expect(isRecoverablePairingError('device not found')).toBe(false);
  });
});
