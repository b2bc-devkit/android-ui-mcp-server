/**
 * Selector Engine for XPath queries on UI hierarchy
 */

import { DOMParser } from '@xmldom/xmldom';
import xpath from 'xpath';
import { UiNode } from './xmlParser.js';

/**
 * A matched element with its center coordinates and the underlying UiNode.
 */
export interface ElementMatch {
  /** The parsed UI node that matched the selector. */
  node: UiNode;
  /** X coordinate of the element's center. */
  centerX: number;
  /** Y coordinate of the element's center. */
  centerY: number;
}

/**
 * Convert UIAutomator XML to standard DOM for XPath queries
 */
function createDomFromXml(xmlContent: string): Document {
  const parser = new DOMParser();
  return parser.parseFromString(xmlContent, 'text/xml') as unknown as Document;
}

const xmlParseCache = new Map<string, { doc: Document; timestamp: number }>();
const CACHE_TTL_MS = 1000; // 1 second

/**
 * Get or parse DOM from XML content, caching the result
 */
function getCachedDom(xmlContent: string): Document {
  const now = Date.now();
  const cached = xmlParseCache.get(xmlContent);
  
  if (cached && now - cached.timestamp < CACHE_TTL_MS) {
    return cached.doc;
  }
  
  const doc = createDomFromXml(xmlContent);
  xmlParseCache.set(xmlContent, { doc, timestamp: now });
  
  // Evict oldest (Map preserves insertion order)
  if (xmlParseCache.size > 10) {
    const oldestKey = xmlParseCache.keys().next().value;
    if (oldestKey !== undefined) {
      xmlParseCache.delete(oldestKey);
    }
  }
  
  return doc;
}

/**
 * Extract bounds from an XML element
 */
function extractBounds(element: Element): { left: number; top: number; right: number; bottom: number } {
  const boundsAttr = element.getAttribute('bounds') || '[0,0][0,0]';
  const match = boundsAttr.match(/\[(\d+),(\d+)\]\[(\d+),(\d+)\]/);
  
  if (!match) {
    return { left: 0, top: 0, right: 0, bottom: 0 };
  }
  
  return {
    left: parseInt(match[1], 10),
    top: parseInt(match[2], 10),
    right: parseInt(match[3], 10),
    bottom: parseInt(match[4], 10)
  };
}

/**
 * Calculate center point from bounds
 */
function calculateCenter(bounds: { left: number; top: number; right: number; bottom: number }): { x: number; y: number } {
  return {
    x: Math.round((bounds.left + bounds.right) / 2),
    y: Math.round((bounds.top + bounds.bottom) / 2)
  };
}

/**
 * Executes an XPath query on UIAutomator XML and returns matching elements
 * with their center coordinates.
 * @param xmlContent - Raw UI hierarchy XML.
 * @param xpathSelector - XPath expression to evaluate.
 * @returns Array of matched elements (empty if none or on error).
 */
export function queryByXPath(xmlContent: string, xpathSelector: string): ElementMatch[] {
  const doc = getCachedDom(xmlContent);
  const results: ElementMatch[] = [];
  
  try {
    // Execute XPath query
    const nodes = xpath.select(xpathSelector, doc);
    
    if (!nodes || !Array.isArray(nodes)) {
      return results;
    }
    
    for (const node of nodes) {
      if ((node as Node).nodeType === 1) { // Element node
        const element = node as Element;
        const bounds = extractBounds(element);
        const center = calculateCenter(bounds);
        
        // Create a simplified UiNode from the matched element
        const uiNode: UiNode = {
          index: parseInt(element.getAttribute('index') || '0', 10),
          text: element.getAttribute('text') || '',
          resourceId: element.getAttribute('resource-id') || '',
          className: element.getAttribute('class') || '',
          packageName: element.getAttribute('package') || '',
          contentDesc: element.getAttribute('content-desc') || '',
          checkable: element.getAttribute('checkable') === 'true',
          checked: element.getAttribute('checked') === 'true',
          clickable: element.getAttribute('clickable') === 'true',
          enabled: element.getAttribute('enabled') === 'true',
          focusable: element.getAttribute('focusable') === 'true',
          focused: element.getAttribute('focused') === 'true',
          scrollable: element.getAttribute('scrollable') === 'true',
          longClickable: element.getAttribute('long-clickable') === 'true',
          password: element.getAttribute('password') === 'true',
          selected: element.getAttribute('selected') === 'true',
          visible: bounds.right > bounds.left && bounds.bottom > bounds.top,
          bounds,
          center,
          children: []
        };
        
        results.push({
          node: uiNode,
          centerX: center.x,
          centerY: center.y
        });
      }
    }
  } catch (error) {
    console.error('XPath query error:', error);
  }
  
  return results;
}

/**
 * Finds the first element matching an XPath selector.
 * @param xmlContent - Raw UI hierarchy XML.
 * @param xpathSelector - XPath expression to evaluate.
 * @returns The first match, or `null` if none found.
 */
export function findFirstByXPath(xmlContent: string, xpathSelector: string): ElementMatch | null {
  const matches = queryByXPath(xmlContent, xpathSelector);
  return matches.length > 0 ? matches[0] : null;
}

// ─── Unified Selector Resolution ──────────────────────────────────────────────

/** The type of selector resolved by {@link resolveSelector}. */
type SelectorType = 'xpath' | 'resourceId' | 'contentDesc' | 'className' | 'text';

/**
 * The result of resolving a unified selector string into a typed selector
 * with a ready-to-use XPath expression.
 */
export interface ResolvedSelector {
  /** The resolved selector type. */
  type: SelectorType;
  /** The original selector string as provided by the caller. */
  original: string;
  /** Ready-to-use XPath expression derived from the selector */
  xpath: string;
}

/**
 * Escape a string value for use inside XPath single-quoted literals.
 * XPath 1.0 has no escape sequences, so values containing single quotes
 * must be built with concat().
 */
function xpathStringLiteral(value: string): string {
  if (!value.includes("'")) {
    return `'${value}'`;
  }
  // Split on single quotes and rejoin with concat()
  const parts = value.split("'").map((part) => `'${part}'`);
  return `concat(${parts.join(`, "'", `)})`;
}

/**
 * Resolve a unified selector string to its type and an XPath expression.
 *
 * Supported formats:
 *   //...            → raw XPath (any expression starting with // or (/ )
 *   @id:<val>        → resource-id match
 *   @desc:<val>      → content-desc match
 *   @class:<val>     → class/className match
 *   @text:<val>      → explicit text match
 *   text=<val>       → explicit text match (Playwright-style alias)
 *   className:<val>  → class/className match (human-friendly alias for @class:)
 *   resourceId:<val> → resource-id match (human-friendly alias for @id:)
 *   contentDesc:<val>→ content-desc match (human-friendly alias for @desc:)
 *   id:<val>         → resource-id match (short alias for @id:)
 *   <plain text>     → implicit text match (shorthand for @text:)
 */
export function resolveSelector(selector: string): ResolvedSelector {
  const s = (selector || '').trim();

  if (s.startsWith('//') || s.startsWith('(/')) {
    return { type: 'xpath', original: s, xpath: s };
  }

  if (s.startsWith('@id:')) {
    const val = s.slice(4);
    return {
      type: 'resourceId',
      original: s,
      xpath: `//*[@resource-id=${xpathStringLiteral(val)}]`
    };
  }

  if (s.startsWith('@desc:')) {
    const val = s.slice(6);
    return {
      type: 'contentDesc',
      original: s,
      xpath: `//*[@content-desc=${xpathStringLiteral(val)}]`
    };
  }

  if (s.startsWith('@class:')) {
    const val = s.slice(7);
    return {
      type: 'className',
      original: s,
      xpath: `//*[@class=${xpathStringLiteral(val)}]`
    };
  }

  if (s.startsWith('@text:')) {
    const val = s.slice(6);
    return {
      type: 'text',
      original: s,
      xpath: `//*[@text=${xpathStringLiteral(val)}]`
    };
  }

  // Playwright-style text= prefix
  if (s.startsWith('text=')) {
    const val = s.slice(5);
    return {
      type: 'text',
      original: s,
      xpath: `//*[@text=${xpathStringLiteral(val)}]`
    };
  }

  // Human-friendly aliases (without @ sigil)
  if (s.startsWith('className:')) {
    const val = s.slice(10);
    return {
      type: 'className',
      original: s,
      xpath: `//*[@class=${xpathStringLiteral(val)}]`
    };
  }

  if (s.startsWith('resourceId:')) {
    const val = s.slice(11);
    return {
      type: 'resourceId',
      original: s,
      xpath: `//*[@resource-id=${xpathStringLiteral(val)}]`
    };
  }

  if (s.startsWith('contentDesc:')) {
    const val = s.slice(12);
    return {
      type: 'contentDesc',
      original: s,
      xpath: `//*[@content-desc=${xpathStringLiteral(val)}]`
    };
  }

  // Short id: alias (without full resource path)
  if (s.startsWith('id:')) {
    const val = s.slice(3);
    return {
      type: 'resourceId',
      original: s,
      xpath: `//*[@resource-id=${xpathStringLiteral(val)}]`
    };
  }

  // Fallback: treat as literal text
  return {
    type: 'text',
    original: s,
    xpath: `//*[@text=${xpathStringLiteral(s)}]`
  };
}

/**
 * Return true for any supported selector format (XPath or short-hand).
 */
export function isValidSelector(selector: string): boolean {
  return typeof selector === 'string' && selector.trim().length > 0;
}

// ─── End Unified Selector Resolution ──────────────────────────────────────────

/**
 * Fluent builder for constructing XPath selectors from common conditions.
 * Chainable methods accumulate predicates that are joined with `and`.
 */
export class SelectorBuilder {
  private conditions: string[] = [];

  /** Adds an exact `@text` match condition. */
  byText(text: string): SelectorBuilder {
    this.conditions.push(`@text=${xpathStringLiteral(text)}`);
    return this;
  }
  
  byTextContains(text: string): SelectorBuilder {
    this.conditions.push(`contains(@text, ${xpathStringLiteral(text)})`);
    return this;
  }
  
  byResourceId(resourceId: string): SelectorBuilder {
    this.conditions.push(`@resource-id=${xpathStringLiteral(resourceId)}`);
    return this;
  }
  
  byResourceIdContains(resourceId: string): SelectorBuilder {
    this.conditions.push(`contains(@resource-id, ${xpathStringLiteral(resourceId)})`);
    return this;
  }
  
  byClass(className: string): SelectorBuilder {
    this.conditions.push(`@class=${xpathStringLiteral(className)}`);
    return this;
  }
  
  byContentDesc(contentDesc: string): SelectorBuilder {
    this.conditions.push(`@content-desc=${xpathStringLiteral(contentDesc)}`);
    return this;
  }
  
  byContentDescContains(contentDesc: string): SelectorBuilder {
    this.conditions.push(`contains(@content-desc, ${xpathStringLiteral(contentDesc)})`);
    return this;
  }
  
  clickable(): SelectorBuilder {
    this.conditions.push(`@clickable='true'`);
    return this;
  }
  
  enabled(): SelectorBuilder {
    this.conditions.push(`@enabled='true'`);
    return this;
  }
  
  focused(): SelectorBuilder {
    this.conditions.push(`@focused='true'`);
    return this;
  }
  
  scrollable(): SelectorBuilder {
    this.conditions.push(`@scrollable='true'`);
    return this;
  }

  byPackage(packageName: string): SelectorBuilder {
    this.conditions.push(`@package=${xpathStringLiteral(packageName)}`);
    return this;
  }
  
  /**
   * Builds the final XPath expression from accumulated conditions.
   * @returns An XPath string like `//node[@text='...' and @clickable='true']`.
   */
  build(): string {
    if (this.conditions.length === 0) {
      return '//node';
    }
    return `//node[${this.conditions.join(' and ')}]`;
  }
}

/**
 * Creates a new {@link SelectorBuilder} instance for fluent XPath construction.
 * @returns A fresh SelectorBuilder.
 */
export function selector(): SelectorBuilder {
  return new SelectorBuilder();
}

/**
 * Validates XPath syntax by test-compiling the expression against a minimal document.
 * @param xpathSelector - The XPath expression to validate.
 * @returns `true` if the expression is syntactically valid.
 */
export function isValidXPath(xpathSelector: string): boolean {
  try {
    // Create a minimal document to test the XPath
    const parser = new DOMParser();
    const doc = parser.parseFromString('<root/>', 'text/xml') as unknown as Document;
    xpath.select(xpathSelector, doc);
    return true;
  } catch {
    return false;
  }
}

/**
 * Common XPath patterns for frequently used UI element queries.
 * Each property is a function that returns a ready-to-use XPath string.
 */
export const XPathPatterns = {
  // Find by exact text
  byText: (text: string) => `//node[@text=${xpathStringLiteral(text)}]`,
  
  // Find by text containing substring
  byTextContains: (text: string) => `//node[contains(@text, ${xpathStringLiteral(text)})]`,
  
  // Find by resource ID
  byResourceId: (id: string) => `//node[@resource-id=${xpathStringLiteral(id)}]`,
  
  // Find by resource ID ending with
  byResourceIdEndsWith: (id: string) => `//node[contains(@resource-id, ${xpathStringLiteral(id)})]`,
  
  // Find by class
  byClass: (className: string) => `//node[@class=${xpathStringLiteral(className)}]`,
  
  // Find by content description
  byContentDesc: (desc: string) => `//node[@content-desc=${xpathStringLiteral(desc)}]`,
  
  // Find all clickable elements
  allClickable: () => `//node[@clickable='true']`,
  
  // Find all buttons
  allButtons: () => `//node[@class='android.widget.Button']`,
  
  // Find all text views
  allTextViews: () => `//node[@class='android.widget.TextView']`,
  
  // Find all edit texts (input fields)
  allEditTexts: () => `//node[@class='android.widget.EditText']`,
  
  // Find all image views
  allImageViews: () => `//node[@class='android.widget.ImageView']`,
  
  // Find focused element
  focused: () => `//node[@focused='true']`,
  
  // Find by index within parent
  byIndex: (index: number) => `//node[@index='${index}']`,
  
  // Combine text and class
  textWithClass: (text: string, className: string) => 
    `//node[@text=${xpathStringLiteral(text)} and @class=${xpathStringLiteral(className)}]`
};
