import { mkdtempSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import {
  END_MARKER,
  EXAMPLES_END_MARKER,
  EXAMPLES_START_MARKER,
  LOCALE_CONFIG,
  START_MARKER,
  buildGeneratedExampleContent,
  buildGeneratedParameterContent,
  detectEol,
  examplesMatchSchema,
  extractParameterDescriptions,
  syncToolDocContent,
  syncToolDocs,
} from './syncToolDocs.mjs';

const broadcastDefinition = {
  name: 'adb_broadcast_intent',
  input_schema: {
    type: 'object',
    properties: {
      action: {
        type: 'string',
        description: "Intent action to broadcast (e.g. 'com.example.MY_ACTION')",
      },
      extra: {
        type: 'string',
        description: "Optional string extra in the form 'key=value' (passed via --es)",
      },
      serial: {
        type: 'string',
        description: 'Optional device serial to target when multiple Android devices are connected',
      },
    },
    required: ['action'],
  },
};

function englishDoc(table) {
  return `# adb_broadcast_intent

Send a broadcast.

## Description

Manual prose stays untouched.

## Parameters

${table}

## Examples

\`\`\`json
{"action":"com.example.GO"}
\`\`\`
`;
}

describe('syncToolDocs.buildGeneratedParameterContent', () => {
  it('builds rows exclusively from input_schema in deterministic order', () => {
    const lines = buildGeneratedParameterContent(broadcastDefinition, 'en');
    expect(lines[0]).toBe('| Parameter | Type | Required | Description |');
    expect(lines).toContain(
      "| action | string | ✓ | Intent action to broadcast (e.g. 'com.example.MY_ACTION') |",
    );
    expect(lines).toContain(
      "| extra | string |  | Optional string extra in the form 'key=value' (passed via --es) |",
    );
    expect(lines.join('\n')).not.toContain('packageName');
    expect(lines.join('\n')).not.toContain('extras');
  });

  it('includes a default column only when the schema declares a default', () => {
    const lines = buildGeneratedParameterContent(
      {
        input_schema: {
          properties: {
            timeoutMs: { type: 'number', default: 5000, description: 'Timeout' },
            serial: { type: 'string', description: 'Serial' },
          },
          required: [],
        },
      },
      'en',
    );
    expect(lines[0]).toBe('| Parameter | Type | Required | Default | Description |');
    expect(lines).toContain('| timeoutMs | number |  | `5000` | Timeout |');
    expect(lines).toContain('| serial | string |  | — | Serial |');
  });

  it('renders arrays, objects and enum values from the schema', () => {
    const lines = buildGeneratedParameterContent(
      {
        input_schema: {
          properties: {
            actions: {
              type: 'array',
              items: { type: 'object' },
              description: 'Actions to execute',
            },
            direction: {
              type: 'string',
              enum: ['portrait', 'landscape'],
              description: 'Target direction',
            },
            region: { type: 'object', description: 'Crop region' },
          },
          required: [],
        },
      },
      'en',
    );
    expect(lines).toContain('| actions | array<object> |  | Actions to execute |');
    expect(lines).toContain(
      '| direction | string |  | Target direction. Allowed values: `portrait`, `landscape`. |',
    );
    expect(lines).toContain('| region | object |  | Crop region |');
  });

  it('uses the localized no-parameter sentence for parameterless tools', () => {
    expect(buildGeneratedParameterContent({ input_schema: { properties: {} } }, 'pl')).toEqual([
      'Brak wymaganych parametrów.',
    ]);
  });
});

describe('syncToolDocs.syncToolDocContent', () => {
  it('replaces only the parameter section and preserves surrounding prose', () => {
    const original = englishDoc(`| Parameter | Type | Required | Description |
|-----------|------|----------|-------------|
| action | string | ✓ | Old action description |
| packageName | string | | Removed stale row |`);
    const updated = syncToolDocContent(original, broadcastDefinition, 'en');
    expect(updated).toContain('Manual prose stays untouched.');
    expect(updated).toContain(START_MARKER);
    expect(updated).toContain(END_MARKER);
    expect(updated).toContain('| extra | string |');
    expect(updated).not.toContain('Removed stale row');
    expect(updated).toContain('## Examples');
  });

  it('preserves localized descriptions for exact parameter names', () => {
    const original = `# x

## Opis

Proza.

## Parametry

| Parametr | Typ | Wymagany | Opis |
|----------|-----|----------|------|
| action | string | ✓ | Polski opis akcji |
| packageName | string | | Nieaktualne pole |

## Przykłady
`;
    const updated = syncToolDocContent(original, broadcastDefinition, 'pl');
    expect(updated).toContain('| action | string | ✓ | Polski opis akcji |');
    expect(updated).toContain(
      "| extra | string |  | Optional string extra in the form 'key=value' (passed via --es) |",
    );
  });

  it('carries localized descriptions across semantic legacy renames', () => {
    const definition = {
      input_schema: {
        properties: {
          package: { type: 'string', description: 'Package name to inspect' },
        },
        required: ['package'],
      },
    };
    const original = `# x

## Opis

## Parametry

| Parametr | Typ | Wymagany | Opis |
|----------|-----|----------|------|
| packageName | string | ✓ | Nazwa pakietu aplikacji |

## Przykłady
`;
    const updated = syncToolDocContent(original, definition, 'pl');
    expect(updated).toContain('| package | string | ✓ | Nazwa pakietu aplikacji |');
  });

  it('is idempotent', () => {
    const original = englishDoc(`| Parameter | Type | Required | Description |
|-----------|------|----------|-------------|
| action | string | ✓ | Old action description |`);
    const once = syncToolDocContent(original, broadcastDefinition, 'en');
    const twice = syncToolDocContent(once, broadcastDefinition, 'en');
    expect(twice).toBe(once);
  });

  it('preserves CRLF line endings', () => {
    const original = englishDoc(`| Parameter | Type | Required | Description |
|-----------|------|----------|-------------|
| action | string | ✓ | Old action description |`).replaceAll('\n', '\r\n');
    const updated = syncToolDocContent(original, broadcastDefinition, 'en');
    expect(detectEol(updated)).toBe('\r\n');
    expect(updated).toContain(`<!-- TOOL_PARAMETERS_START -->\r\n`);
  });
});


describe('syncToolDocs examples', () => {
  it('builds a canonical schema-valid example from required parameters', () => {
    const lines = buildGeneratedExampleContent(broadcastDefinition);
    expect(lines[0]).toBe('```json');
    expect(lines.at(-1)).toBe('```');
    expect(lines.join('\n')).toContain('"action": "com.example.myapp.MY_ACTION"');
    expect(lines.join('\n')).not.toContain('serial');
  });

  it('preserves hand-written examples when every json block matches the schema', () => {
    const original = englishDoc(`| Parameter | Type | Required | Description |
|-----------|------|----------|-------------|
| action | string | ✓ | Old action description |`);
    expect(examplesMatchSchema(original, broadcastDefinition, 'en')).toBe(true);
    const updated = syncToolDocContent(original, broadcastDefinition, 'en');
    expect(updated).toContain('{"action":"com.example.GO"}');
    expect(updated).not.toContain(EXAMPLES_START_MARKER);
  });

  it('replaces examples that use removed parameters or miss required input', () => {
    const original = englishDoc(`| Parameter | Type | Required | Description |
|-----------|------|----------|-------------|
| action | string | ✓ | Old action description |`).replace(
      '{"action":"com.example.GO"}',
      '{"action":"com.example.GO","packageName":"com.example"}',
    );
    expect(examplesMatchSchema(original, broadcastDefinition, 'en')).toBe(false);
    const updated = syncToolDocContent(original, broadcastDefinition, 'en');
    expect(updated).toContain(EXAMPLES_START_MARKER);
    expect(updated).toContain(EXAMPLES_END_MARKER);
    expect(updated).toContain('"action": "com.example.myapp.MY_ACTION"');
    expect(updated).not.toContain('packageName');
    expect(examplesMatchSchema(updated, broadcastDefinition, 'en')).toBe(true);
  });

  it('uses a meaningful override for conditional-input tools', () => {
    const definition = {
      name: 'ui_click',
      input_schema: {
        properties: {
          xpath: { type: 'string', description: 'XPath selector' },
          x: { type: 'number', description: 'X coordinate' },
          y: { type: 'number', description: 'Y coordinate' },
        },
        required: [],
      },
    };
    expect(buildGeneratedExampleContent(definition).join('\n')).toContain(
      "\"xpath\": \"//node[@text='Login']\"",
    );
  });
});

describe('syncToolDocs.extractParameterDescriptions', () => {
  it('unescapes markdown pipes in table cells', () => {
    const original = englishDoc(`| Parameter | Type | Required | Description |
|-----------|------|----------|-------------|
| action | string | ✓ | Use a \\| b separator |
| extra | string | | Old extra description |`);
    const extracted = extractParameterDescriptions(original, 'en');
    expect(extracted.get('action')).toBe('Use a | b separator');
  });
});

describe('syncToolDocs.syncToolDocs', () => {
  let fixtureRoot;

  afterEach(() => {
    if (fixtureRoot) rmSync(fixtureRoot, { recursive: true, force: true });
    fixtureRoot = undefined;
  });

  it('updates every locale file in a docs tree and is clean on a second check', () => {
    fixtureRoot = mkdtempSync(join(tmpdir(), 'sync-tool-docs-'));
    const definition = {
      name: 'demo_tool',
      input_schema: {
        properties: { text: { type: 'string', description: 'Text to type' } },
        required: ['text'],
      },
    };
    for (const [locale, config] of Object.entries(LOCALE_CONFIG)) {
      const dir = join(fixtureRoot, 'docs', 'tools', locale);
      mkdirSync(dir, { recursive: true });
      writeFileSync(
        join(dir, 'demo_tool.md'),
        `# demo_tool\n\n## Description\n\n## ${config.heading}\n\nOld.\n\n## ${config.examplesHeading}\n`,
        'utf8',
      );
    }

    const check = syncToolDocs({ root: fixtureRoot, definitions: [definition], check: true });
    expect(check.changed).toHaveLength(12);
    expect(check.missing).toEqual([]);

    const written = syncToolDocs({ root: fixtureRoot, definitions: [definition] });
    expect(written.changed).toHaveLength(12);
    const english = readFileSync(join(fixtureRoot, 'docs/tools/en/demo_tool.md'), 'utf8');
    expect(english).toContain('| text | string | ✓ | Text to type |');

    const clean = syncToolDocs({ root: fixtureRoot, definitions: [definition], check: true });
    expect(clean.changed).toEqual([]);
  });
});
