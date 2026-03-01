/**
 * UI Module Exports
 */

export { UiAutomatorBridge, getUiAutomatorBridge, createUiAutomatorBridge } from './uiAutomatorBridge.js';
export type { UiAutomatorConfig, ClickResult, SwipeResult, InputTextResult, LaunchAppResult } from './uiAutomatorBridge.js';

export { parseUiXml, flattenUiTree, findByText, findByResourceId, findByClassName, findByContentDesc, treeToJson } from './xmlParser.js';
export type { UiNode, UiTree } from './xmlParser.js';

export { queryByXPath, findFirstByXPath, SelectorBuilder, selector, isValidXPath, XPathPatterns } from './selectorEngine.js';
export type { ElementMatch } from './selectorEngine.js';
