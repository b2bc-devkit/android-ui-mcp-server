/**
 * UIAutomator2 Bridge - Integration layer for UI automation
 */

// biome-ignore lint/performance/noNamespaceImport: Node.js built-in module
import * as fs from 'node:fs';
// biome-ignore lint/performance/noNamespaceImport: Node.js built-in module
import * as os from 'node:os';
// biome-ignore lint/performance/noNamespaceImport: Node.js built-in module
import * as path from 'node:path';
import { type AdbClient, getAdbClient } from '../adb/adbClient.js';
import {
  type ElementMatch,
  findFirstByXPath,
  isValidXPath,
  queryByXPath,
} from './selectorEngine.js';
import { parseUiXml, type UiNode, type UiTree } from './xmlParser.js';

/** Configuration options for the UiAutomatorBridge. */
export interface UiAutomatorConfig {
  /** Timeout (ms) for a single UI hierarchy dump attempt. */
  dumpTimeout?: number;
  /** Number of retry attempts for UI hierarchy dumps. */
  retryAttempts?: number;
  /** Delay (ms) between retry attempts. */
  retryDelay?: number;
}

/** Result of a click operation. */
export interface ClickResult {
  success: boolean;
  /** X coordinate that was tapped. */
  x?: number;
  /** Y coordinate that was tapped. */
  y?: number;
  /** The element that was clicked (when resolved by selector). */
  element?: UiNode;
  error?: string;
}

/** Result of a swipe operation. */
export interface SwipeResult {
  success: boolean;
  error?: string;
}

/** Result of a text input operation. */
export interface InputTextResult {
  success: boolean;
  error?: string;
}

/** Result of an app launch operation. */
export interface LaunchAppResult {
  success: boolean;
  output?: string;
  error?: string;
}

/**
 * High-level bridge for UI automation via UIAutomator2.
 *
 * Wraps {@link AdbClient} to provide XPath-based element finding, clicking,
 * text input, swiping, app launching, and element wait operations.
 * Caches the UI hierarchy XML for a short TTL to avoid redundant dumps.
 */
export class UiAutomatorBridge {
  private adb: AdbClient;
  private config: UiAutomatorConfig;
  private cachedXml: string | null = null;
  private cachedTree: UiTree | null = null;
  private cacheTimestamp: number = 0;
  private readonly cacheTtlMs = 500; // Cache valid for 500ms

  /**
   * Creates a new UiAutomatorBridge.
   * @param adb - Optional AdbClient instance (defaults to the singleton).
   * @param config - Optional configuration for dump timeout and retries.
   */
  constructor(adb?: AdbClient, config?: UiAutomatorConfig) {
    this.adb = adb || getAdbClient();
    this.config = {
      dumpTimeout: config?.dumpTimeout || 10000,
      retryAttempts: config?.retryAttempts || 3,
      retryDelay: config?.retryDelay || 500,
    };
  }

  /**
   * Dumps the UI hierarchy XML from the device, with caching and retries.
   * @returns The raw XML string of the current UI hierarchy.
   * @throws Error if all retry attempts fail.
   */
  async dumpUiHierarchy(): Promise<string> {
    const now = Date.now();

    // Return cached version if still valid
    if (this.cachedXml && now - this.cacheTimestamp < this.cacheTtlMs) {
      return this.cachedXml;
    }

    let lastError: string = 'Unknown error';

    // biome-ignore lint/style/noNonNullAssertion: constructor always populates retryAttempts with a default
    for (let attempt = 0; attempt < this.config.retryAttempts!; attempt++) {
      try {
        const localPath = path.join(os.tmpdir(), `ui_dump_${Date.now()}.xml`);
        // biome-ignore lint/performance/noAwaitInLoops: sequential retry required
        const result = await this.adb.dumpUiHierarchy(localPath);

        if (!result.success || !result.path) {
          lastError = result.error || 'Failed to dump UI hierarchy';
          continue;
        }

        // Read the XML content
        const xmlContent = fs.readFileSync(result.path, 'utf-8');

        // Clean up temp file
        try {
          fs.unlinkSync(result.path);
        } catch {
          // Ignore cleanup errors
        }

        // Update cache
        this.cachedXml = xmlContent;
        this.cacheTimestamp = now;

        return xmlContent;
      } catch (error: unknown) {
        const err = error as { message?: string };
        lastError = err.message || 'Dump failed';

        // biome-ignore lint/style/noNonNullAssertion: constructor always populates retryAttempts with a default
        if (attempt < this.config.retryAttempts! - 1) {
          // biome-ignore lint/style/noNonNullAssertion: constructor always populates retryDelay with a default
          await this.delay(this.config.retryDelay!);
        }
      }
    }

    throw new Error(
      `Failed to dump UI hierarchy after ${this.config.retryAttempts} attempts: ${lastError}`,
    );
  }

  /**
   * Gets the parsed UI tree, using a cached version when still valid.
   * @returns The parsed {@link UiTree}.
   */
  async getUiTree(): Promise<UiTree> {
    const now = Date.now();

    // Return cached version if still valid
    if (this.cachedTree && now - this.cacheTimestamp < this.cacheTtlMs) {
      return this.cachedTree;
    }

    const xml = await this.dumpUiHierarchy();
    const tree = parseUiXml(xml);

    this.cachedTree = tree;

    return tree;
  }

  /**
   * Clears the cached UI hierarchy XML and parsed tree.
   */
  clearCache(): void {
    this.cachedXml = null;
    this.cachedTree = null;
    this.cacheTimestamp = 0;
  }

  /**
   * Finds all elements matching an XPath selector.
   * @param selector - XPath expression.
   * @returns Array of matching elements.
   * @throws Error if the XPath is invalid.
   */
  async findByXPath(selector: string): Promise<ElementMatch[]> {
    if (!isValidXPath(selector)) {
      throw new Error(`Invalid XPath selector: ${selector}`);
    }

    const xml = await this.dumpUiHierarchy();
    return queryByXPath(xml, selector);
  }

  /**
   * Finds the first element matching an XPath selector.
   * @param selector - XPath expression.
   * @returns The first match, or `null` if none found.
   * @throws Error if the XPath is invalid.
   */
  async findFirstByXPath(selector: string): Promise<ElementMatch | null> {
    if (!isValidXPath(selector)) {
      throw new Error(`Invalid XPath selector: ${selector}`);
    }

    const xml = await this.dumpUiHierarchy();
    return findFirstByXPath(xml, selector);
  }

  /**
   * Clicks on an element identified by XPath selector.
   * @param selector - XPath expression identifying the element to click.
   * @returns Result indicating success with tap coordinates, or failure.
   */
  async click(selector: string): Promise<ClickResult> {
    try {
      // Clear cache to get fresh UI state
      this.clearCache();

      const element = await this.findFirstByXPath(selector);

      if (!element) {
        return {
          success: false,
          error: `No element found matching selector: ${selector}`,
        };
      }

      const { centerX, centerY, node } = element;

      if (!node.enabled) {
        return {
          success: false,
          error: 'Element is not enabled',
        };
      }

      if (!node.visible) {
        return {
          success: false,
          error: 'Element is not visible',
        };
      }

      const result = await this.adb.tap(centerX, centerY);

      // Clear cache after click
      this.clearCache();

      if (!result.success) {
        return {
          success: false,
          error: result.error || 'Tap failed',
        };
      }

      return {
        success: true,
        x: centerX,
        y: centerY,
        element: node,
      };
    } catch (error: unknown) {
      const err = error as { message?: string };
      return {
        success: false,
        error: err.message || 'Click failed',
      };
    }
  }

  /**
   * Clicks at specific screen coordinates.
   * @param x - X coordinate.
   * @param y - Y coordinate.
   * @returns Result indicating success with tap coordinates, or failure.
   */
  async clickAt(x: number, y: number): Promise<ClickResult> {
    try {
      const result = await this.adb.tap(x, y);

      // Clear cache after click
      this.clearCache();

      if (!result.success) {
        return {
          success: false,
          error: result.error || 'Tap failed',
        };
      }

      return {
        success: true,
        x,
        y,
      };
    } catch (error: unknown) {
      const err = error as { message?: string };
      return {
        success: false,
        error: err.message || 'Click failed',
      };
    }
  }

  /**
   * Inputs text into an element identified by XPath selector.
   * First clicks the element to focus it, then types the text.
   * @param selector - XPath expression identifying the input field.
   * @param text - The text to type.
   * @returns Result indicating success or failure.
   */
  async inputText(selector: string, text: string): Promise<InputTextResult> {
    try {
      // First, click on the element to focus it
      const clickResult = await this.click(selector);

      if (!clickResult.success) {
        return {
          success: false,
          error: `Failed to focus element: ${clickResult.error}`,
        };
      }

      // Wait for keyboard to appear
      await this.delay(300);

      // Clear any existing text (triple tap to select all, then delete)
      await this.adb.keyEvent(67); // KEYCODE_DEL - just as a reset

      // Type the text
      const inputResult = await this.adb.inputText(text);

      // Clear cache after input
      this.clearCache();

      if (!inputResult.success) {
        return {
          success: false,
          error: inputResult.error || 'Input text failed',
        };
      }

      return { success: true };
    } catch (error: unknown) {
      const err = error as { message?: string };
      return {
        success: false,
        error: err.message || 'Input text failed',
      };
    }
  }

  /**
   * Inputs text directly without focusing an element first (assumes focus is already set).
   * @param text - The text to type.
   * @returns Result indicating success or failure.
   */
  async inputTextDirect(text: string): Promise<InputTextResult> {
    try {
      const inputResult = await this.adb.inputText(text);

      // Clear cache after input
      this.clearCache();

      if (!inputResult.success) {
        return {
          success: false,
          error: inputResult.error || 'Input text failed',
        };
      }

      return { success: true };
    } catch (error: unknown) {
      const err = error as { message?: string };
      return {
        success: false,
        error: err.message || 'Input text failed',
      };
    }
  }

  /**
   * Performs a swipe gesture between two coordinates.
   * @param fromX - Start X coordinate.
   * @param fromY - Start Y coordinate.
   * @param toX - End X coordinate.
   * @param toY - End Y coordinate.
   * @param durationMs - Optional swipe duration in milliseconds.
   * @returns Result indicating success or failure.
   */
  async swipe(
    fromX: number,
    fromY: number,
    toX: number,
    toY: number,
    durationMs?: number,
  ): Promise<SwipeResult> {
    try {
      const result = await this.adb.swipe(fromX, fromY, toX, toY, durationMs);

      // Clear cache after swipe
      this.clearCache();

      if (!result.success) {
        return {
          success: false,
          error: result.error || 'Swipe failed',
        };
      }

      return { success: true };
    } catch (error: unknown) {
      const err = error as { message?: string };
      return {
        success: false,
        error: err.message || 'Swipe failed',
      };
    }
  }

  /**
   * Swipes from the center of an element in a given direction.
   * @param selector - XPath expression identifying the element.
   * @param direction - Swipe direction: 'up', 'down', 'left', or 'right'.
   * @param distance - Optional swipe distance in pixels (default 300).
   * @returns Result indicating success or failure.
   */
  async swipeOnElement(
    selector: string,
    direction: 'up' | 'down' | 'left' | 'right',
    distance?: number,
  ): Promise<SwipeResult> {
    try {
      const element = await this.findFirstByXPath(selector);

      if (!element) {
        return {
          success: false,
          error: `No element found matching selector: ${selector}`,
        };
      }

      const { centerX, centerY } = element;
      const swipeDistance = distance || 300;

      let toX = centerX;
      let toY = centerY;

      switch (direction) {
        case 'up':
          toY = centerY - swipeDistance;
          break;
        case 'down':
          toY = centerY + swipeDistance;
          break;
        case 'left':
          toX = centerX - swipeDistance;
          break;
        case 'right':
          toX = centerX + swipeDistance;
          break;
      }

      return this.swipe(centerX, centerY, toX, toY);
    } catch (error: unknown) {
      const err = error as { message?: string };
      return {
        success: false,
        error: err.message || 'Swipe failed',
      };
    }
  }

  /**
   * Launches an application by package name using `monkey`.
   * @param packageName - The Android package name to launch.
   * @returns Result indicating success or failure.
   */
  async launchApp(packageName: string): Promise<LaunchAppResult> {
    try {
      const result = await this.adb.launchApp(packageName);

      // Clear cache after launch
      this.clearCache();

      // Wait for app to start
      await this.delay(1000);

      if (!result.success) {
        return {
          success: false,
          error: result.error || 'Launch failed',
        };
      }

      return {
        success: true,
        output: result.output,
      };
    } catch (error: unknown) {
      const err = error as { message?: string };
      return {
        success: false,
        error: err.message || 'Launch failed',
      };
    }
  }

  /**
   * Gets the device screen resolution.
   * @returns `{ width, height }` or `null` if it cannot be determined.
   */
  async getScreenSize(): Promise<{ width: number; height: number } | null> {
    return this.adb.getScreenSize();
  }

  /**
   * Waits for an element matching the selector to appear in the UI hierarchy.
   * @param selector - XPath expression to poll for.
   * @param timeoutMs - Optional timeout in milliseconds (default 10000).
   * @returns The matched element, or `null` if it does not appear within the timeout.
   */
  async waitForElement(selector: string, timeoutMs?: number): Promise<ElementMatch | null> {
    const timeout = timeoutMs || 10000;
    const startTime = Date.now();
    const pollInterval = 500;

    while (Date.now() - startTime < timeout) {
      this.clearCache();
      // biome-ignore lint/performance/noAwaitInLoops: sequential polling required
      const element = await this.findFirstByXPath(selector);

      if (element) {
        return element;
      }

      await this.delay(pollInterval);
    }

    return null;
  }

  /**
   * Waits for an element matching the selector to disappear from the UI hierarchy.
   * @param selector - XPath expression to poll for.
   * @param timeoutMs - Optional timeout in milliseconds (default 10000).
   * @returns `true` if the element disappeared within the timeout, `false` otherwise.
   */
  async waitForElementGone(selector: string, timeoutMs?: number): Promise<boolean> {
    const timeout = timeoutMs || 10000;
    const startTime = Date.now();
    const pollInterval = 500;

    while (Date.now() - startTime < timeout) {
      this.clearCache();
      // biome-ignore lint/performance/noAwaitInLoops: sequential polling required
      const element = await this.findFirstByXPath(selector);

      if (!element) {
        return true;
      }

      await this.delay(pollInterval);
    }

    return false;
  }

  /**
   * Helper to delay execution
   */
  private delay(ms: number): Promise<void> {
    return new Promise((resolve) => setTimeout(resolve, ms));
  }
}

// Singleton instance
let bridgeInstance: UiAutomatorBridge | null = null;

/**
 * Returns the singleton UiAutomatorBridge instance.
 * @returns The shared UiAutomatorBridge.
 */
export function getUiAutomatorBridge(): UiAutomatorBridge {
  if (!bridgeInstance) {
    bridgeInstance = new UiAutomatorBridge();
  }
  return bridgeInstance;
}
