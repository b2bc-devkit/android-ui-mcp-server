/**
 * UIAutomator2 Bridge - Integration layer for UI automation
 */

import * as fs from 'fs';
import * as path from 'path';
import * as os from 'os';
import { AdbClient, getAdbClient } from '../adb/adbClient.js';
import { parseUiXml, UiTree, UiNode, flattenUiTree } from './xmlParser.js';
import { queryByXPath, findFirstByXPath, ElementMatch, isValidXPath } from './selectorEngine.js';

export interface UiAutomatorConfig {
  dumpTimeout?: number;
  retryAttempts?: number;
  retryDelay?: number;
}

export interface ClickResult {
  success: boolean;
  x?: number;
  y?: number;
  element?: UiNode;
  error?: string;
}

export interface SwipeResult {
  success: boolean;
  error?: string;
}

export interface InputTextResult {
  success: boolean;
  error?: string;
}

export interface LaunchAppResult {
  success: boolean;
  output?: string;
  error?: string;
}

export class UiAutomatorBridge {
  private adb: AdbClient;
  private config: UiAutomatorConfig;
  private cachedXml: string | null = null;
  private cachedTree: UiTree | null = null;
  private cacheTimestamp: number = 0;
  private readonly cacheTtlMs = 500; // Cache valid for 500ms

  constructor(adb?: AdbClient, config?: UiAutomatorConfig) {
    this.adb = adb || getAdbClient();
    this.config = {
      dumpTimeout: config?.dumpTimeout || 10000,
      retryAttempts: config?.retryAttempts || 3,
      retryDelay: config?.retryDelay || 500
    };
  }

  /**
   * Dump UI hierarchy and get raw XML
   */
  async dumpUiHierarchy(): Promise<string> {
    const now = Date.now();
    
    // Return cached version if still valid
    if (this.cachedXml && (now - this.cacheTimestamp) < this.cacheTtlMs) {
      return this.cachedXml;
    }

    let lastError: string = 'Unknown error';
    
    for (let attempt = 0; attempt < this.config.retryAttempts!; attempt++) {
      try {
        const localPath = path.join(os.tmpdir(), `ui_dump_${Date.now()}.xml`);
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
        
        if (attempt < this.config.retryAttempts! - 1) {
          await this.delay(this.config.retryDelay!);
        }
      }
    }
    
    throw new Error(`Failed to dump UI hierarchy after ${this.config.retryAttempts} attempts: ${lastError}`);
  }

  /**
   * Get parsed UI tree
   */
  async getUiTree(): Promise<UiTree> {
    const now = Date.now();
    
    // Return cached version if still valid
    if (this.cachedTree && (now - this.cacheTimestamp) < this.cacheTtlMs) {
      return this.cachedTree;
    }
    
    const xml = await this.dumpUiHierarchy();
    const tree = parseUiXml(xml);
    
    this.cachedTree = tree;
    
    return tree;
  }

  /**
   * Clear cached UI data
   */
  clearCache(): void {
    this.cachedXml = null;
    this.cachedTree = null;
    this.cacheTimestamp = 0;
  }

  /**
   * Find elements by XPath selector
   */
  async findByXPath(selector: string): Promise<ElementMatch[]> {
    if (!isValidXPath(selector)) {
      throw new Error(`Invalid XPath selector: ${selector}`);
    }
    
    const xml = await this.dumpUiHierarchy();
    return queryByXPath(xml, selector);
  }

  /**
   * Find first element by XPath selector
   */
  async findFirstByXPath(selector: string): Promise<ElementMatch | null> {
    if (!isValidXPath(selector)) {
      throw new Error(`Invalid XPath selector: ${selector}`);
    }
    
    const xml = await this.dumpUiHierarchy();
    return findFirstByXPath(xml, selector);
  }

  /**
   * Click on element by XPath selector
   */
  async click(selector: string): Promise<ClickResult> {
    try {
      // Clear cache to get fresh UI state
      this.clearCache();
      
      const element = await this.findFirstByXPath(selector);
      
      if (!element) {
        return {
          success: false,
          error: `No element found matching selector: ${selector}`
        };
      }
      
      const { centerX, centerY, node } = element;
      
      if (!node.enabled) {
        return {
          success: false,
          error: 'Element is not enabled'
        };
      }
      
      if (!node.visible) {
        return {
          success: false,
          error: 'Element is not visible'
        };
      }
      
      const result = await this.adb.tap(centerX, centerY);
      
      // Clear cache after click
      this.clearCache();
      
      if (!result.success) {
        return {
          success: false,
          error: result.error || 'Tap failed'
        };
      }
      
      return {
        success: true,
        x: centerX,
        y: centerY,
        element: node
      };
    } catch (error: unknown) {
      const err = error as { message?: string };
      return {
        success: false,
        error: err.message || 'Click failed'
      };
    }
  }

  /**
   * Click at specific coordinates
   */
  async clickAt(x: number, y: number): Promise<ClickResult> {
    try {
      const result = await this.adb.tap(x, y);
      
      // Clear cache after click
      this.clearCache();
      
      if (!result.success) {
        return {
          success: false,
          error: result.error || 'Tap failed'
        };
      }
      
      return {
        success: true,
        x,
        y
      };
    } catch (error: unknown) {
      const err = error as { message?: string };
      return {
        success: false,
        error: err.message || 'Click failed'
      };
    }
  }

  /**
   * Input text into element
   */
  async inputText(selector: string, text: string): Promise<InputTextResult> {
    try {
      // First, click on the element to focus it
      const clickResult = await this.click(selector);
      
      if (!clickResult.success) {
        return {
          success: false,
          error: `Failed to focus element: ${clickResult.error}`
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
          error: inputResult.error || 'Input text failed'
        };
      }
      
      return { success: true };
    } catch (error: unknown) {
      const err = error as { message?: string };
      return {
        success: false,
        error: err.message || 'Input text failed'
      };
    }
  }

  /**
   * Input text without focusing (assumes element is already focused)
   */
  async inputTextDirect(text: string): Promise<InputTextResult> {
    try {
      const inputResult = await this.adb.inputText(text);
      
      // Clear cache after input
      this.clearCache();
      
      if (!inputResult.success) {
        return {
          success: false,
          error: inputResult.error || 'Input text failed'
        };
      }
      
      return { success: true };
    } catch (error: unknown) {
      const err = error as { message?: string };
      return {
        success: false,
        error: err.message || 'Input text failed'
      };
    }
  }

  /**
   * Perform swipe gesture
   */
  async swipe(fromX: number, fromY: number, toX: number, toY: number, durationMs?: number): Promise<SwipeResult> {
    try {
      const result = await this.adb.swipe(fromX, fromY, toX, toY, durationMs);
      
      // Clear cache after swipe
      this.clearCache();
      
      if (!result.success) {
        return {
          success: false,
          error: result.error || 'Swipe failed'
        };
      }
      
      return { success: true };
    } catch (error: unknown) {
      const err = error as { message?: string };
      return {
        success: false,
        error: err.message || 'Swipe failed'
      };
    }
  }

  /**
   * Swipe on element (start from element center)
   */
  async swipeOnElement(selector: string, direction: 'up' | 'down' | 'left' | 'right', distance?: number): Promise<SwipeResult> {
    try {
      const element = await this.findFirstByXPath(selector);
      
      if (!element) {
        return {
          success: false,
          error: `No element found matching selector: ${selector}`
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
        error: err.message || 'Swipe failed'
      };
    }
  }

  /**
   * Launch an application by package name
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
          error: result.error || 'Launch failed'
        };
      }
      
      return {
        success: true,
        output: result.output
      };
    } catch (error: unknown) {
      const err = error as { message?: string };
      return {
        success: false,
        error: err.message || 'Launch failed'
      };
    }
  }

  /**
   * Get screen size
   */
  async getScreenSize(): Promise<{ width: number; height: number } | null> {
    return this.adb.getScreenSize();
  }

  /**
   * Wait for element to appear
   */
  async waitForElement(selector: string, timeoutMs?: number): Promise<ElementMatch | null> {
    const timeout = timeoutMs || 10000;
    const startTime = Date.now();
    const pollInterval = 500;
    
    while (Date.now() - startTime < timeout) {
      this.clearCache();
      const element = await this.findFirstByXPath(selector);
      
      if (element) {
        return element;
      }
      
      await this.delay(pollInterval);
    }
    
    return null;
  }

  /**
   * Wait for element to disappear
   */
  async waitForElementGone(selector: string, timeoutMs?: number): Promise<boolean> {
    const timeout = timeoutMs || 10000;
    const startTime = Date.now();
    const pollInterval = 500;
    
    while (Date.now() - startTime < timeout) {
      this.clearCache();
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
    return new Promise(resolve => setTimeout(resolve, ms));
  }
}

// Singleton instance
let bridgeInstance: UiAutomatorBridge | null = null;

export function getUiAutomatorBridge(): UiAutomatorBridge {
  if (!bridgeInstance) {
    bridgeInstance = new UiAutomatorBridge();
  }
  return bridgeInstance;
}

export function createUiAutomatorBridge(adb?: AdbClient, config?: UiAutomatorConfig): UiAutomatorBridge {
  return new UiAutomatorBridge(adb, config);
}
