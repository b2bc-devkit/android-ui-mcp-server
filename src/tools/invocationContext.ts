import { AsyncLocalStorage } from 'node:async_hooks';

export interface ToolInvocationContext {
  id: number;
  name: string;
  startedAt: number;
  agentId?: string;
  agentLabel?: string;
}

const invocationStorage = new AsyncLocalStorage<ToolInvocationContext>();

export function runWithToolInvocationContext<T>(
  context: ToolInvocationContext,
  callback: () => Promise<T>
): Promise<T> {
  return invocationStorage.run(context, callback);
}

export function getToolInvocationContext(): ToolInvocationContext | undefined {
  return invocationStorage.getStore();
}

export function getToolInvocationLabel(): string {
  const context = getToolInvocationContext();
  if (!context) {
    return 'unscoped';
  }

  return `${context.name}#${context.id}`;
}
