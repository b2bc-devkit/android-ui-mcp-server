#!/usr/bin/env node

/**
 * Injects a language navigation bar into all README files.
 *
 * Scans README*.md files in the project root, generates a cross-linked
 * language switcher bar, and inserts/updates it between HTML comment markers
 * right after the H1 title. The current language is bolded.
 *
 * Idempotent: running multiple times produces the same output. If the nav bar
 * already exists (markers found), the old block is removed and a fresh one is
 * inserted after the H1 — this also fixes incorrect positioning or line-ending
 * issues from prior runs. If a language is added or removed, all files are
 * updated on the next run.
 *
 * Handles both LF and CRLF line endings, preserving the original EOL style.
 *
 * Usage:
 *   node scripts/injectReadmeLangNav.mjs
 *
 * Exit codes:
 *   0 - all files processed successfully
 *   1 - no README files found
 */

import { readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const __dirname = dirname(fileURLToPath(import.meta.url));
const projectRoot = resolve(__dirname, '..');

const START_MARKER = '<!-- LANG_NAV_START -->';
const END_MARKER = '<!-- LANG_NAV_END -->';

// Matches the H1 title line + the blank line that follows it (LF or CRLF).
const H1_REGEX = /^(# [^\n]+)\r?\n\r?\n/m;
// Extracts the language code from a README filename (README.pl.md → 'pl').
const README_LANG_REGEX = /^README\.([a-z]+)\.md$/;

const LANGUAGE_LABELS = {
  en: 'English',
  pl: 'Polski',
  de: 'Deutsch',
  es: 'Español',
  fr: 'Français',
  ar: 'العربية',
  hi: 'हिन्दी',
  ja: '日本語',
  ko: '한국어',
  pt: 'Português',
  ru: 'Русский',
  zh: '中文',
};

const TAG = '[readme-lang-nav]';

/**
 * Extracts the language code from a README filename.
 * README.md → 'en', README.pl.md → 'pl', etc.
 * @param {string} filename - The README filename.
 * @returns {string | null} The language code, or null if not a README.
 */
function getLangCode(filename) {
  if (filename === 'README.md') return 'en';
  const match = README_LANG_REGEX.exec(filename);
  return match ? match[1] : null;
}

export { getLangCode };

/**
 * Detects the line ending used in the content.
 * @param {string} content - The file content.
 * @returns {string} '\r\n' if CRLF, otherwise '\n'.
 */
function detectEol(content) {
  return content.includes('\r\n') ? '\r\n' : '\n';
}

export { detectEol };

/**
 * Finds all README*.md files in the project root.
 * @returns {Array<{filename: string, langCode: string}>} Sorted by language code.
 */
function findReadmes() {
  const entries = readdirSync(projectRoot, { withFileTypes: true });
  const readmes = [];
  for (const entry of entries) {
    if (!entry.isFile()) continue;
    const langCode = getLangCode(entry.name);
    if (langCode) {
      readmes.push({ filename: entry.name, langCode });
    }
  }
  readmes.sort((a, b) => a.langCode.localeCompare(b.langCode));
  return readmes;
}

/**
 * Builds the language navigation bar markdown for a given current language.
 * @param {Array<{filename: string, langCode: string}>} readmes - All README files.
 * @param {string} currentLang - The language code of the current file.
 * @param {string} eol - The line ending to use.
 * @returns {string} The nav bar markdown (including markers).
 */
function buildNavBar(readmes, currentLang, eol) {
  const links = [];
  for (const { filename, langCode } of readmes) {
    const label = LANGUAGE_LABELS[langCode] ?? langCode;
    const link = `[${label}](${filename})`;
    if (langCode === currentLang) {
      links.push(`**${link}**`);
    } else {
      links.push(link);
    }
  }
  const bar = links.join(' | ');
  return `${START_MARKER}${eol}${bar}${eol}${END_MARKER}`;
}

export { buildNavBar };

/**
 * Removes an existing nav bar block from the content.
 *
 * Finds the marker pair, removes everything from the start marker to the end
 * marker inclusive, plus up to one trailing blank line (2 newline characters).
 * Leading newlines left behind are also trimmed so the H1 is at position 0.
 * @param {string} content - The file content.
 * @returns {string} Content with the nav bar block removed.
 */
function removeNavBar(content) {
  const startIdx = content.indexOf(START_MARKER);
  if (startIdx === -1) return content;
  const endIdx = content.indexOf(END_MARKER, startIdx);
  if (endIdx === -1) return content;

  let removeEnd = endIdx + END_MARKER.length;

  // Consume up to 2 trailing newlines (one blank line, LF or CRLF).
  let newlinesConsumed = 0;
  while (removeEnd < content.length && newlinesConsumed < 2) {
    const char = content[removeEnd];
    if (char === '\r') {
      removeEnd++;
    } else if (char === '\n') {
      removeEnd++;
      newlinesConsumed++;
    } else {
      break;
    }
  }

  let cleaned = content.slice(0, startIdx) + content.slice(removeEnd);

  // Trim leading newlines so the H1 starts at position 0.
  let start = 0;
  while (start < cleaned.length && (cleaned[start] === '\r' || cleaned[start] === '\n')) {
    start++;
  }
  cleaned = cleaned.slice(start);

  return cleaned;
}

export { removeNavBar };

/**
 * Injects or updates the nav bar in a single README file's content.
 *
 * If an existing nav bar block is found, it is removed first (fixing any
 * incorrect positioning or line-ending issues from prior runs). The new nav
 * bar is then inserted right after the H1 title + blank line.
 * @param {string} content - The original file content.
 * @param {string} navBar - The nav bar markdown (including markers).
 * @param {string} eol - The line ending to use.
 * @returns {string} The updated content.
 */
function injectNavBar(content, navBar, eol) {
  const cleaned = removeNavBar(content);

  const match = H1_REGEX.exec(cleaned);
  if (match) {
    const insertPos = match.index + match[0].length;
    const before = cleaned.slice(0, insertPos);
    const after = cleaned.slice(insertPos);
    return `${before}${navBar}${eol}${eol}${after}`;
  }

  return `${navBar}${eol}${eol}${cleaned}`;
}

export { injectNavBar };

function main() {
  const readmes = findReadmes();
  if (readmes.length === 0) {
    console.error(`${TAG} No README files found.`);
    process.exit(1);
  }

  let modified = 0;
  for (const { filename, langCode } of readmes) {
    const filePath = join(projectRoot, filename);
    const content = readFileSync(filePath, 'utf8');
    const eol = detectEol(content);
    const navBar = buildNavBar(readmes, langCode, eol);
    const newContent = injectNavBar(content, navBar, eol);

    if (newContent !== content) {
      writeFileSync(filePath, newContent, 'utf8');
      modified++;
      console.log(`${TAG} Updated ${filename}`);
    }
  }

  const unchanged = readmes.length - modified;
  console.log(`${TAG} Done. ${modified} file(s) updated, ${unchanged} unchanged.`);
}

// Run main only when invoked directly (not when imported by tests).
const isMain = process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url);
if (isMain) {
  try {
    main();
  } catch (err) {
    console.error(`${TAG} Error:`, err);
    process.exit(1);
  }
}
