import { describe, expect, it } from 'vitest';
import { findTool, getToolDefinitions, listTools, tools } from '../../src/tools/registry.js';

const KNOWN_PREFIXES = ['adb_', 'ui_', 'pw_'];

describe('tool registry contract', () => {
  it('registers at least one tool', () => {
    expect(tools.length).toBeGreaterThan(0);
  });

  it('has unique tool names', () => {
    const names = tools.map((t) => t.definition.name);
    const unique = new Set(names);
    expect(unique.size).toBe(names.length);
  });

  it('every tool name uses a recognized category prefix', () => {
    for (const tool of tools) {
      const name = tool.definition.name;
      const hasKnownPrefix = KNOWN_PREFIXES.some((prefix) => name.startsWith(prefix));
      expect(
        hasKnownPrefix,
        `tool "${name}" does not use a known prefix (${KNOWN_PREFIXES.join(', ')})`,
      ).toBe(true);
    }
  });

  it('every tool has a non-empty description', () => {
    for (const tool of tools) {
      expect(
        tool.definition.description,
        `tool "${tool.definition.name}" has empty description`,
      ).toBeTruthy();
      expect(tool.definition.description.trim().length).toBeGreaterThan(0);
    }
  });

  it('every tool has a well-formed JSON-schema-like inputSchema', () => {
    for (const tool of tools) {
      const schema = tool.definition.inputSchema;
      expect(schema.type, `tool "${tool.definition.name}" schema type`).toBe('object');
      expect(typeof schema.properties, `tool "${tool.definition.name}" schema properties`).toBe(
        'object',
      );
      expect(Array.isArray(schema.required), `tool "${tool.definition.name}" schema required`).toBe(
        true,
      );

      // Every required field must be declared in properties.
      for (const requiredField of schema.required) {
        expect(
          Object.hasOwn(schema.properties, requiredField),
          `tool "${tool.definition.name}" requires "${requiredField}" but it is not declared in properties`,
        ).toBe(true);
      }
    }
  });

  it('every tool has a callable execute function', () => {
    for (const tool of tools) {
      expect(typeof tool.execute, `tool "${tool.definition.name}" execute`).toBe('function');
    }
  });

  it('getToolDefinitions mirrors the registered tools', () => {
    const defs = getToolDefinitions();
    expect(defs).toHaveLength(tools.length);
    expect(defs.map((d) => d.name).sort()).toEqual(tools.map((t) => t.definition.name).sort());
  });

  it('listTools exposes name + description for every registered tool', () => {
    const list = listTools();
    expect(list).toHaveLength(tools.length);
    for (const entry of list) {
      expect(entry.name).toBeTruthy();
      expect(entry.description).toBeTruthy();
    }
  });

  it('findTool resolves every registered tool by name', () => {
    for (const tool of tools) {
      const found = findTool(tool.definition.name);
      expect(found).toBeDefined();
      expect(found?.definition.name).toBe(tool.definition.name);
    }
  });

  it('findTool returns undefined for unknown tool names', () => {
    expect(findTool('does_not_exist')).toBeUndefined();
  });
});
