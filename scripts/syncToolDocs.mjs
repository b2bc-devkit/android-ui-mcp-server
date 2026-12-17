#!/usr/bin/env node

/**
 * Synchronizes localized tool documentation parameter sections with the live
 * MCP tool schemas exported by the Rust tool registry.
 *
 * The generated part of every document is wrapped in TOOL_PARAMETERS markers.
 * Structure (parameter names, types, required flags, defaults and enum values)
 * always comes from input_schema(). English descriptions are the schema
 * descriptions verbatim. Localized descriptions are preserved when the same
 * parameter was already documented; a small alias table carries descriptions
 * across semantic renames from the pre-schema docs (for example packageName
 * → package). Newly introduced parameters fall back to the schema description
 * until a localized description is written into the generated table.
 *
 * Usage:
 *   node scripts/syncToolDocs.mjs           # update docs in place
 *   node scripts/syncToolDocs.mjs --check   # fail if docs are out of date
 */

import { execFileSync } from 'node:child_process';
import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const __dirname = dirname(fileURLToPath(import.meta.url));
const projectRoot = resolve(__dirname, '..');
const TAG = '[sync-tool-docs]';
const BACKSLASH = String.fromCharCode(92);

export const START_MARKER = '<!-- TOOL_PARAMETERS_START -->';
export const END_MARKER = '<!-- TOOL_PARAMETERS_END -->';
export const EXAMPLES_START_MARKER = '<!-- TOOL_EXAMPLES_START -->';
export const EXAMPLES_END_MARKER = '<!-- TOOL_EXAMPLES_END -->';

export const LOCALE_CONFIG = Object.freeze({
  ar: {
    heading: 'المعاملات',
    examplesHeading: 'أمثلة',
    headingVariants: ['المعاملات', 'المعلمات'],
    labels: {
      parameter: 'المعامل',
      type: 'النوع',
      required: 'مطلوب',
      default: 'افتراضي',
      description: 'الوصف',
    },
    noParameters: 'لا توجد معاملات مطلوبة.',
    enumLabel: 'القيم المسموح بها',
  },
  de: {
    heading: 'Parameter',
    examplesHeading: 'Beispiele',
    headingVariants: ['Parameter'],
    labels: {
      parameter: 'Parameter',
      type: 'Typ',
      required: 'Erforderlich',
      default: 'Standardwert',
      description: 'Beschreibung',
    },
    noParameters: 'Keine Parameter erforderlich.',
    enumLabel: 'Zulässige Werte',
  },
  en: {
    heading: 'Parameters',
    examplesHeading: 'Examples',
    headingVariants: ['Parameters'],
    labels: {
      parameter: 'Parameter',
      type: 'Type',
      required: 'Required',
      default: 'Default',
      description: 'Description',
    },
    noParameters: 'No parameters required.',
    enumLabel: 'Allowed values',
  },
  es: {
    heading: 'Parámetros',
    examplesHeading: 'Ejemplos',
    headingVariants: ['Parámetros'],
    labels: {
      parameter: 'Parámetro',
      type: 'Tipo',
      required: 'Requerido',
      default: 'Predeterminado',
      description: 'Descripción',
    },
    noParameters: 'No se requieren parámetros.',
    enumLabel: 'Valores permitidos',
  },
  fr: {
    heading: 'Paramètres',
    examplesHeading: 'Exemples',
    headingVariants: ['Paramètres'],
    labels: {
      parameter: 'Paramètre',
      type: 'Type',
      required: 'Requis',
      default: 'Défaut',
      description: 'Description',
    },
    noParameters: 'Aucun paramètre requis.',
    enumLabel: 'Valeurs autorisées',
  },
  hi: {
    heading: 'पैरामीटर',
    examplesHeading: 'उदाहरण',
    headingVariants: ['पैरामीटर'],
    labels: {
      parameter: 'पैरामीटर',
      type: 'प्रकार',
      required: 'आवश्यक',
      default: 'डिफ़ॉल्ट',
      description: 'विवरण',
    },
    noParameters: 'कोई पैरामीटर आवश्यक नहीं है।',
    enumLabel: 'अनुमत मान',
  },
  ja: {
    heading: 'パラメータ',
    examplesHeading: '例',
    headingVariants: ['パラメータ'],
    labels: {
      parameter: 'パラメータ',
      type: '型',
      required: '必須',
      default: 'デフォルト',
      description: '説明',
    },
    noParameters: 'パラメータは不要です。',
    enumLabel: '使用可能な値',
  },
  ko: {
    heading: '파라미터',
    examplesHeading: '예제',
    headingVariants: ['파라미터', '매개변수'],
    labels: {
      parameter: '파라미터',
      type: '타입',
      required: '필수',
      default: '기본값',
      description: '설명',
    },
    noParameters: '파라미터가 필요하지 않습니다.',
    enumLabel: '허용 값',
  },
  pl: {
    heading: 'Parametry',
    examplesHeading: 'Przykłady',
    headingVariants: ['Parametry'],
    labels: {
      parameter: 'Parametr',
      type: 'Typ',
      required: 'Wymagany',
      default: 'Domyślnie',
      description: 'Opis',
    },
    noParameters: 'Brak wymaganych parametrów.',
    enumLabel: 'Dozwolone wartości',
  },
  pt: {
    heading: 'Parâmetros',
    examplesHeading: 'Exemplos',
    headingVariants: ['Parâmetros'],
    labels: {
      parameter: 'Parâmetro',
      type: 'Tipo',
      required: 'Obrigatório',
      default: 'Padrão',
      description: 'Descrição',
    },
    noParameters: 'Nenhum parâmetro necessário.',
    enumLabel: 'Valores permitidos',
  },
  ru: {
    heading: 'Параметры',
    examplesHeading: 'Примеры',
    headingVariants: ['Параметры'],
    labels: {
      parameter: 'Параметр',
      type: 'Тип',
      required: 'Обязательный',
      default: 'По умолчанию',
      description: 'Описание',
    },
    noParameters: 'Параметры не требуются.',
    enumLabel: 'Допустимые значения',
  },
  zh: {
    heading: '参数',
    examplesHeading: '示例',
    headingVariants: ['参数'],
    labels: {
      parameter: '参数',
      type: '类型',
      required: '必填',
      default: '默认值',
      description: '描述',
    },
    noParameters: '无需参数。',
    enumLabel: '允许的值',
  },
});

/**
 * Renames whose semantics stayed intact when the Rust schemas became the
 * source of truth. Aliases are only used to carry an existing localized
 * description into the first generated table; they never change the emitted
 * parameter names.
 */
const LEGACY_PARAMETER_ALIASES = Object.freeze({
  package: ['packageName'],
  count: ['lines'],
  replace: ['reinstall'],
  keycode: ['key'],
  xpath: ['selector'],
  durationMs: ['duration'],
  timeoutMs: ['timeout'],
  x1: ['startX'],
  y1: ['startY'],
  x2: ['endX'],
  y2: ['endY'],
  host: ['ip'],
  limit: ['lines'],
});


/**
 * Detects the line ending used in the content.
 * @param {string} content - File content.
 * @returns {string} '\r\n' when the file uses CRLF, otherwise '\n'.
 */
export function detectEol(content) {
  return content.includes('\r\n') ? '\r\n' : '\n';
}

function localeConfig(locale) {
  return LOCALE_CONFIG[locale] ?? LOCALE_CONFIG.en;
}

function normalizeParameterName(cell) {
  return cell.replaceAll('`', '').trim();
}

function splitMarkdownTableRow(line) {
  const trimmed = line.trim();
  if (!trimmed.startsWith('|')) return null;
  const withoutLeading = trimmed.slice(1);
  const body = withoutLeading.endsWith('|') ? withoutLeading.slice(0, -1) : withoutLeading;
  const cells = [];
  let current = '';
  for (let index = 0; index < body.length; index++) {
    const char = body[index];
    if (char === BACKSLASH && body[index + 1] === '|') {
      current += '|';
      index++;
    } else if (char === '|') {
      cells.push(current.trim());
      current = '';
    } else {
      current += char;
    }
  }
  cells.push(current.trim());
  return cells;
}

function isSeparatorRow(cells) {
  return cells.length > 0 && cells.every((cell) => /^:?-{3,}:?$/.test(cell));
}

function findParametersSection(lines, locale) {
  const config = localeConfig(locale);
  const acceptedHeadings = new Set(config.headingVariants);
  const start = lines.findIndex((line) => {
    if (!line.startsWith('## ')) return false;
    return acceptedHeadings.has(line.slice(3).trim());
  });
  if (start === -1) {
    throw new Error(`No ${config.heading} section found for locale '${locale}'`);
  }
  let end = lines.length;
  for (let index = start + 1; index < lines.length; index++) {
    if (lines[index].startsWith('## ')) {
      end = index;
      break;
    }
  }
  return { start, end };
}

/**
 * Extracts descriptions from tables in the parameter section, keyed by
 * documented parameter name. The parser intentionally reads the
 * pre-generation document so localized prose can survive regeneration.
 * @param {string} content - Markdown document.
 * @param {string} locale - Locale code.
 * @returns {Map<string, string>} Parameter descriptions keyed by parameter name.
 */
export function extractParameterDescriptions(content, locale) {
  const lines = content.split(/\r?\n/);
  const { start, end } = findParametersSection(lines, locale);
  const descriptions = new Map();
  const section = lines.slice(start + 1, end);

  for (let index = 0; index < section.length; index++) {
    const cells = splitMarkdownTableRow(section[index]);
    if (!cells || isSeparatorRow(cells)) continue;

    const nextCells = index + 1 < section.length ? splitMarkdownTableRow(section[index + 1]) : null;
    if (nextCells && isSeparatorRow(nextCells)) continue; // table header

    const name = normalizeParameterName(cells[0] ?? '');
    const description = cells.at(-1) ?? '';
    if (name && description && !descriptions.has(name)) {
      descriptions.set(name, description);
    }
  }

  return descriptions;
}

function buildSharedDescriptionMemory(documents) {
  const countsByLocale = new Map();
  for (const { locale, content, definition } of documents) {
    if (!countsByLocale.has(locale)) countsByLocale.set(locale, new Map());
    const localeMemory = countsByLocale.get(locale);
    const extracted = extractParameterDescriptions(content, locale);
    const properties = definition.input_schema?.properties ?? {};
    for (const [name, description] of extracted) {
      const schemaDescription = properties[name]?.description;
      // Key memory by the exact schema sentence, not by parameter name: the
      // same name means different things in different tools, while an identical
      // schema description is a semantic reuse safe to translate once.
      if (!schemaDescription || description === schemaDescription) continue;
      if (!localeMemory.has(schemaDescription)) localeMemory.set(schemaDescription, new Map());
      const counts = localeMemory.get(schemaDescription);
      counts.set(description, (counts.get(description) ?? 0) + 1);
    }
  }

  const result = new Map();
  for (const [locale, localeMemory] of countsByLocale) {
    const flattened = new Map();
    for (const [name, counts] of localeMemory) {
      let bestDescription;
      let bestCount = 0;
      for (const [description, count] of counts) {
        if (count > bestCount) {
          bestDescription = description;
          bestCount = count;
        }
      }
      if (bestDescription) flattened.set(name, bestDescription);
    }
    result.set(locale, flattened);
  }
  return result;
}

function legacyCandidates(name) {
  return LEGACY_PARAMETER_ALIASES[name] ?? [];
}

function isGeneratedSchemaFallback(description, spec, schemaDescription, locale) {
  if (description === schemaDescription) return true;
  if (!Array.isArray(spec.enum) || !description.startsWith(schemaDescription)) return false;
  return description.includes(`${localeConfig(locale).enumLabel}:`);
}

function localizedDescription(name, spec, existingDescriptions, sharedMemory, locale) {
  const schemaDescription = typeof spec.description === 'string' ? spec.description : '';
  if (locale === 'en') return schemaDescription;

  const exact = existingDescriptions.get(name);
  // A fallback row copied verbatim from the schema is generated content, not
  // a translation. Treating it as generated lets punctuation/schema fixes
  // regenerate it instead of freezing the first migration's rendering forever.
  if (exact && !isGeneratedSchemaFallback(exact, spec, schemaDescription, locale)) return exact;

  for (const alias of legacyCandidates(name)) {
    const aliased = existingDescriptions.get(alias);
    if (aliased) return aliased;
  }

  const shared = sharedMemory.get(locale)?.get(schemaDescription);
  if (shared) return shared;

  return schemaDescription;
}

function appendEnumValues(description, spec, locale) {
  if (!Array.isArray(spec.enum) || spec.enum.length === 0) return description;
  const values = spec.enum.map(String);
  if (values.every((value) => description.includes(value))) return description;
  const renderedValues = values.map((value) => `\`${value}\``).join(', ');
  const label = localeConfig(locale).enumLabel;
  if (!description) return `${label}: ${renderedValues}.`;
  const separator = /[.!?。！？]$/.test(description) ? ' ' : '. ';
  return `${description}${separator}${label}: ${renderedValues}.`;
}

function formatType(spec) {
  if (spec.type === 'array') {
    const itemType = spec.items && typeof spec.items === 'object' ? spec.items.type : undefined;
    return itemType ? `array<${itemType}>` : 'array';
  }
  return typeof spec.type === 'string' ? spec.type : 'any';
}

function formatDefaultValue(value) {
  const rendered = typeof value === 'string' ? value : JSON.stringify(value);
  return `\`${rendered.replaceAll('`', '\\`')}\``;
}

function escapeTableCell(value) {
  return String(value)
    .replaceAll('|', `${BACKSLASH}|`)
    .replaceAll('\r', ' ')
    .replaceAll('\n', ' ');
}

/**
 * Builds the generated markdown lines for a tool's parameter section.
 * @param {object} definition - Tool definition containing input_schema.
 * @param {string} locale - Locale code.
 * @param {Map<string, string>} existingDescriptions - Existing local descriptions.
 * @param {Map<string, Map<string, string>>} sharedMemory - Shared localized descriptions.
 * @returns {string[]} Generated markdown lines without wrapper markers.
 */
export function buildGeneratedParameterContent(
  definition,
  locale,
  existingDescriptions = new Map(),
  sharedMemory = new Map(),
) {
  const config = localeConfig(locale);
  const schema = definition.input_schema ?? {};
  const properties = schema.properties && typeof schema.properties === 'object' ? schema.properties : {};
  const entries = Object.entries(properties).toSorted(([left], [right]) => (left < right ? -1 : left > right ? 1 : 0));

  if (entries.length === 0) {
    return [config.noParameters];
  }

  const required = new Set(Array.isArray(schema.required) ? schema.required : []);
  const includeDefault = entries.some(([, spec]) =>
    Object.prototype.hasOwnProperty.call(spec, 'default'),
  );
  const labels = config.labels;
  const headings = includeDefault
    ? [labels.parameter, labels.type, labels.required, labels.default, labels.description]
    : [labels.parameter, labels.type, labels.required, labels.description];
  const separator = includeDefault
    ? '|-----------|------|----------|---------|-------------|'
    : '|-----------|------|----------|-------------|';

  const lines = [`| ${headings.join(' | ')} |`, separator];
  for (const [name, spec] of entries) {
    const description = appendEnumValues(
      localizedDescription(name, spec, existingDescriptions, sharedMemory, locale),
      spec,
      locale,
    );
    const cells = [name, formatType(spec), required.has(name) ? '✓' : ''];
    if (includeDefault) {
      cells.push(
        Object.prototype.hasOwnProperty.call(spec, 'default') ? formatDefaultValue(spec.default) : '—',
      );
    }
    cells.push(description);
    lines.push(`| ${cells.map(escapeTableCell).join(' | ')} |`);
  }
  return lines;
}

const PARAMETER_EXAMPLE_VALUES = Object.freeze({
  action: 'android.intent.action.VIEW',
  activity: 'com.example.myapp/.MainActivity',
  actions: [{ type: 'click', xpath: "//node[@text='Login']" }],
  apkPath: '/path/to/app-debug.apk',
  command: 'echo hello',
  component: 'com.example.myapp/.MainActivity',
  count: 100,
  direction: 'landscape',
  durationMs: 300,
  expression: 'document.title',
  host: '192.168.1.100',
  height: 200,
  intervalMs: 500,
  key: 'Enter',
  keycode: 'KEYCODE_BACK',
  limit: 100,
  local: 'tcp:8080',
  localPath: '/tmp/file.txt',
  originalText: 'Loading',
  outputPath: '/tmp/screenshot.png',
  package: 'com.example.myapp',
  packageName: 'com.example.myapp',
  permission: 'android.permission.CAMERA',
  port: 5555,
  quality: 80,
  remote: 'tcp:8080',
  remotePath: '/sdcard/Download/file.txt',
  scale: 0.5,
  script: 'console.log(document.title)',
  search: 'error',
  selector: '#submit-button',
  serial: 'emulator-5554',
  templateBase64: '<base64-encoded-image>',
  text: 'Hello',
  threshold: 0.9,
  timeoutMs: 10000,
  url: 'https://example.com',
  value: 'example value',
  width: 300,
  x: 100,
  x1: 540,
  x2: 540,
  xpath: "//node[@text='Login']",
  y: 200,
  y1: 1400,
  y2: 400,
});

const TOOL_PARAMETER_EXAMPLE_VALUES = Object.freeze({
  adb_broadcast_intent: { action: 'com.example.myapp.MY_ACTION' },
  adb_pull: {
    localPath: '/tmp/file.txt',
    remotePath: '/sdcard/Download/file.txt',
  },
  adb_push: {
    localPath: '/tmp/file.txt',
    remotePath: '/sdcard/Download/file.txt',
  },
  adb_run_as_shell: { command: 'ls files' },
  adb_set_permission: { action: 'grant' },
  adb_shell: { command: 'ls -la /sdcard' },
  pw_fill: { selector: "input[name='email']", value: 'user@example.com' },
  pw_inject_script: { script: 'document.body.dataset.injected = "true"' },
  pw_poll_eval: { expression: 'document.readyState' },
  pw_react_set_input: { selector: "input[name='email']", value: 'user@example.com' },
  pw_set_value: { selector: "input[name='email']", value: 'user@example.com' },
  ui_webview: { command: 'list' },
});

// Tools whose schema intentionally cannot express a one-of requirement still
// need a meaningful canonical example. `ui_click`, for example, accepts either
// xpath or x/y; neither key is individually required by the plain object
// schema, but an empty object is not a useful invocation.
const TOOL_EXAMPLE_OVERRIDES = Object.freeze({
  adb_logcat: { count: 100, filter: '*:E' },
  pw_scroll: { x: 0, y: 300 },
  ui_click: { xpath: "//node[@text='Login']" },
});

function cloneExampleValue(value) {
  return value === undefined ? undefined : JSON.parse(JSON.stringify(value));
}

function objectExample(spec, toolName) {
  const properties = spec.properties && typeof spec.properties === 'object' ? spec.properties : {};
  const example = {};
  for (const [name, child] of Object.entries(properties)) {
    example[name] = exampleValueFor(toolName, name, child);
  }
  return example;
}

function exampleValueFor(toolName, name, spec) {
  const toolValues = TOOL_PARAMETER_EXAMPLE_VALUES[toolName] ?? {};
  if (Object.prototype.hasOwnProperty.call(toolValues, name)) {
    return cloneExampleValue(toolValues[name]);
  }
  if (Object.prototype.hasOwnProperty.call(PARAMETER_EXAMPLE_VALUES, name)) {
    return cloneExampleValue(PARAMETER_EXAMPLE_VALUES[name]);
  }
  if (spec.type === 'number' || spec.type === 'integer') return 1;
  if (spec.type === 'boolean') return true;
  if (spec.type === 'object') return objectExample(spec, toolName);
  if (spec.type === 'array') return [objectExample(spec.items ?? {}, toolName)];
  if (Array.isArray(spec.enum) && spec.enum.length > 0) return spec.enum[0];
  return 'example';
}

function canonicalExample(definition) {
  if (TOOL_EXAMPLE_OVERRIDES[definition.name]) {
    return cloneExampleValue(TOOL_EXAMPLE_OVERRIDES[definition.name]);
  }
  const schema = definition.input_schema ?? {};
  const properties = schema.properties && typeof schema.properties === 'object' ? schema.properties : {};
  const example = {};
  for (const name of Array.isArray(schema.required) ? schema.required : []) {
    example[name] = exampleValueFor(definition.name, name, properties[name] ?? {});
  }
  return example;
}

/**
 * Builds the canonical minimal JSON example for a tool. Hand-written examples
 * are preserved when they validate against the schema; this generated example
 * is the accurate fallback for sections that still describe removed arguments.
 * @param {object} definition - Tool definition containing input_schema.
 * @returns {string[]} Fenced json example lines.
 */
export function buildGeneratedExampleContent(definition) {
  const rendered = JSON.stringify(canonicalExample(definition), null, 2).split('\n');
  return ['```json', ...rendered, '```'];
}

function findExamplesSection(lines, locale) {
  const heading = localeConfig(locale).examplesHeading;
  const start = lines.findIndex((line) => line === `## ${heading}`);
  if (start === -1) {
    throw new Error(`No ${heading} section found for locale '${locale}'`);
  }
  let end = lines.length;
  for (let index = start + 1; index < lines.length; index++) {
    if (lines[index].startsWith('## ')) {
      end = index;
      break;
    }
  }
  return { start, end };
}

function extractJsonExampleBlocks(lines) {
  const blocks = [];
  let inBlock = false;
  let current = [];
  for (const line of lines) {
    const fence = line.trim().toLowerCase();
    if (fence.startsWith('```')) {
      if (!inBlock && (fence === '```json' || fence === '```')) {
        inBlock = true;
        current = [];
      } else if (inBlock) {
        blocks.push(current.join('\n'));
        inBlock = false;
      }
      continue;
    }
    if (inBlock) current.push(line);
  }
  return blocks;
}

function valueMatchesSchemaType(value, type) {
  if (type === 'string') return typeof value === 'string';
  if (type === 'number') return typeof value === 'number' && Number.isFinite(value);
  if (type === 'integer') return Number.isInteger(value);
  if (type === 'boolean') return typeof value === 'boolean';
  if (type === 'array') return Array.isArray(value);
  if (type === 'object') return typeof value === 'object' && value !== null && !Array.isArray(value);
  return true;
}

function exampleMatchesSchema(example, schema) {
  if (typeof example !== 'object' || example === null || Array.isArray(example)) return false;
  const properties = schema.properties && typeof schema.properties === 'object' ? schema.properties : {};
  for (const key of Object.keys(example)) {
    if (!Object.prototype.hasOwnProperty.call(properties, key)) return false;
  }
  for (const key of Array.isArray(schema.required) ? schema.required : []) {
    if (!Object.prototype.hasOwnProperty.call(example, key)) return false;
  }
  for (const [key, value] of Object.entries(example)) {
    const spec = properties[key] ?? {};
    if (spec.type && !valueMatchesSchemaType(value, spec.type)) return false;
    if (Array.isArray(spec.enum) && !spec.enum.includes(value)) return false;
  }
  return true;
}

/**
 * Validates every fenced JSON example in the localized Examples section
 * against the live schema. Unknown keys are treated as invalid even though
 * JSON Schema would technically tolerate them: examples must demonstrate only
 * documented inputs.
 * @param {string} content - Markdown document.
 * @param {object} definition - Tool definition containing input_schema.
 * @param {string} locale - Locale code.
 * @returns {boolean} True when every example is schema-valid.
 */
export function examplesMatchSchema(content, definition, locale) {
  const lines = content.split(/\r?\n/);
  const { start, end } = findExamplesSection(lines, locale);
  const blocks = extractJsonExampleBlocks(lines.slice(start + 1, end));
  if (blocks.length === 0) return false;
  return blocks.every((block) => {
    try {
      return exampleMatchesSchema(JSON.parse(block), definition.input_schema ?? {});
    } catch {
      return false;
    }
  });
}

function replaceExamplesSection(content, definition, locale) {
  const eol = detectEol(content);
  const lines = content.split(/\r?\n/);
  const { start, end } = findExamplesSection(lines, locale);
  const config = localeConfig(locale);
  const generated = buildGeneratedExampleContent(definition);
  const updatedLines = [
    ...lines.slice(0, start),
    `## ${config.examplesHeading}`,
    '',
    EXAMPLES_START_MARKER,
    ...generated,
    EXAMPLES_END_MARKER,
    '',
    ...lines.slice(end),
  ];
  return updatedLines.join(eol);
}

/**
 * Replaces the localized parameter section of one markdown document with the
 * generated schema-driven block. Everything outside the section is preserved.
 * Invalid example sections are replaced by a canonical schema-valid example.
 * @param {string} content - Original markdown document.
 * @param {object} definition - Tool definition containing input_schema.
 * @param {string} locale - Locale code.
 * @param {Map<string, Map<string, string>>} sharedMemory - Shared localized descriptions.
 * @returns {string} Updated markdown document.
 */
export function syncToolDocContent(content, definition, locale, sharedMemory = new Map()) {
  const eol = detectEol(content);
  const lines = content.split(/\r?\n/);
  const { start, end } = findParametersSection(lines, locale);
  const existingDescriptions = extractParameterDescriptions(content, locale);
  const generated = buildGeneratedParameterContent(
    definition,
    locale,
    existingDescriptions,
    sharedMemory,
  );
  const config = localeConfig(locale);

  const updatedLines = [
    ...lines.slice(0, start),
    `## ${config.heading}`,
    '',
    START_MARKER,
    ...generated,
    END_MARKER,
    '',
    ...lines.slice(end),
  ];
  const parametersSynced = updatedLines.join(eol);
  return examplesMatchSchema(parametersSynced, definition, locale)
    ? parametersSynced
    : replaceExamplesSection(parametersSynced, definition, locale);
}

/**
 * Loads live tool definitions by asking the Rust registry for its canonical
 * serialization. This keeps the generator data-driven instead of parsing Rust
 * source or duplicating schemas in JavaScript.
 * @param {string} root - Project root used as cargo working directory.
 * @returns {Array<object>} Tool definitions sorted by the registry.
 */
export function loadToolDefinitions(root = projectRoot) {
  const output = execFileSync(
    'cargo',
    ['run', '--quiet', '-p', 'mcp-server', '--example', 'tool_schemas'],
    { cwd: root, encoding: 'utf8', maxBuffer: 16 * 1024 * 1024 },
  );
  return JSON.parse(output);
}

function readDocuments(root, definitions) {
  const documents = [];
  const missing = [];
  for (const locale of Object.keys(LOCALE_CONFIG)) {
    const localeDir = join(root, 'docs', 'tools', locale);
    if (!existsSync(localeDir)) {
      missing.push(`${locale}/`);
      continue;
    }
    for (const definition of definitions) {
      const relativePath = join('docs', 'tools', locale, `${definition.name}.md`);
      const absolutePath = join(root, relativePath);
      if (!existsSync(absolutePath)) {
        missing.push(`${locale}/${definition.name}.md`);
        continue;
      }
      documents.push({
        locale,
        definition,
        relativePath,
        absolutePath,
        content: readFileSync(absolutePath, 'utf8'),
      });
    }
  }
  return { documents, missing };
}

/**
 * Synchronizes every localized tool document under docs/tools.
 * @param {object} options - Synchronization options.
 * @param {string} [options.root] - Project root.
 * @param {Array<object>} [options.definitions] - Tool definitions; loaded from Rust when omitted.
 * @param {boolean} [options.check] - Only report whether files would change.
 * @returns {{changed: string[], missing: string[], scanned: number, invalidExamples: string[]}} Synchronization result.
 */
export function syncToolDocs({ root = projectRoot, definitions, check = false } = {}) {
  const resolvedDefinitions = definitions ?? loadToolDefinitions(root);
  const { documents, missing } = readDocuments(root, resolvedDefinitions);
  const sharedMemory = buildSharedDescriptionMemory(documents);
  const changed = [];
  const invalidExamples = [];

  for (const document of documents) {
    const updated = syncToolDocContent(
      document.content,
      document.definition,
      document.locale,
      sharedMemory,
    );
    if (!examplesMatchSchema(updated, document.definition, document.locale)) {
      invalidExamples.push(document.relativePath);
    }
    if (updated !== document.content) {
      changed.push(document.relativePath);
      if (!check) writeFileSync(document.absolutePath, updated, 'utf8');
    }
  }

  return { changed, missing, scanned: documents.length, invalidExamples };
}

function parseArgs(argv) {
  return {
    check: argv.includes('--check'),
    root: argv.includes('--root') ? resolve(argv[argv.indexOf('--root') + 1]) : projectRoot,
    schemaFile: argv.includes('--schema-file') ? argv[argv.indexOf('--schema-file') + 1] : undefined,
  };
}

function main() {
  const args = parseArgs(process.argv.slice(2));
  const definitions = args.schemaFile
    ? JSON.parse(readFileSync(args.schemaFile, 'utf8'))
    : loadToolDefinitions(args.root);
  const result = syncToolDocs({ root: args.root, definitions, check: args.check });

  for (const missing of result.missing) {
    console.error(`${TAG} Missing document: ${missing}`);
  }
  if (result.missing.length > 0) {
    process.exitCode = 1;
    return;
  }
  if (result.invalidExamples.length > 0) {
    console.error(`${TAG} Examples failed schema validation:`);
    for (const path of result.invalidExamples) console.error(`  ${path}`);
    process.exitCode = 1;
    return;
  }

  const action = args.check ? 'would update' : 'updated';
  console.log(
    `${TAG} ${action} ${result.changed.length} of ${result.scanned} localized tool documents.`,
  );
  if (args.check && result.changed.length > 0) {
    console.error(`${TAG} Out-of-date documents:`);
    for (const path of result.changed) console.error(`  ${path}`);
    process.exitCode = 1;
  }
}

const isMain = process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url);
if (isMain) {
  try {
    main();
  } catch (error) {
    console.error(`${TAG} Error:`, error);
    process.exit(1);
  }
}
