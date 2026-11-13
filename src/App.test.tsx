import { describe, expect, it, vi, beforeEach } from 'vitest';
import { act } from 'react';
import { createRoot, Root } from 'react-dom/client';
import App from './App';
import * as tauriCore from '@tauri-apps/api/core';

// @ts-expect-error React act flag for test environments
globalThis.IS_REACT_ACT_ENVIRONMENT = true;

// Mock do @tauri-apps/api/core
vi.mock('@tauri-apps/api/core', () => ({
  invoke: vi.fn(),
}));

describe('App Component - Resiliência e Concorrência IPC', () => {
  const mockItems = [
    { id: 'app:firefox', name: 'Firefox', description: 'Web Browser', kind: 'app' },
    { id: 'cmd:lock', name: 'Lock Screen', description: 'hyprlock', kind: 'shell' },
  ];

  let container: HTMLDivElement;
  let root: Root;

  beforeEach(() => {
    vi.clearAllMocks();
    container = document.createElement('div');
    document.body.appendChild(container);
    root = createRoot(container);
  });

  it('previne reentrância em rajadas de Enter (debouncing / isExecutingRef)', async () => {
    let executeResolve: (value: string) => void;
    const executePromise = new Promise<string>((resolve) => {
      executeResolve = resolve;
    });

    const invokeMock = vi.mocked(tauriCore.invoke);
    invokeMock.mockImplementation(async (cmd) => {
      if (cmd === 'get_items') {
        return mockItems;
      }
      if (cmd === 'execute_item') {
        return executePromise;
      }
      if (cmd === 'hide_window') {
        return undefined;
      }
      return undefined;
    });

    await act(async () => {
      root.render(<App />);
    });

    // Aguarda o flush das promises do useEffect inicial
    await act(async () => {
      await Promise.resolve();
    });

    const input = container.querySelector('input')!;
    expect(input).not.toBeNull();

    // Dispara múltiplas rajadas de Enter consecutivas
    await act(async () => {
      input.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true }));
      input.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true }));
      input.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true }));
    });

    // execute_item deve ter sido chamado exatamente uma vez devido ao isExecutingRef
    const executeCalls = invokeMock.mock.calls.filter(([cmd]) => cmd === 'execute_item');
    expect(executeCalls.length).toBe(1);
    expect(executeCalls[0][1]).toEqual({ id: 'app:firefox' });

    // Conclui a execução anterior
    await act(async () => {
      executeResolve!('');
      await Promise.resolve();
    });

    const hideCalls = invokeMock.mock.calls.filter(([cmd]) => cmd === 'hide_window');
    expect(hideCalls.length).toBeGreaterThanOrEqual(1);

    // Após terminar (bloco finally), uma nova tecla Enter deve conseguir executar novamente
    invokeMock.mockResolvedValueOnce('');
    await act(async () => {
      input.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true }));
      await Promise.resolve();
    });

    const updatedCalls = invokeMock.mock.calls.filter(([cmd]) => cmd === 'execute_item');
    expect(updatedCalls.length).toBe(2);
  });

  it('valida ciclo único de IPC no atalho Ctrl+R sem chamada redundante a get_items', async () => {
    const invokeMock = vi.mocked(tauriCore.invoke);
    const reloadedItems = [
      { id: 'app:chrome', name: 'Google Chrome', description: 'Web Browser', kind: 'app' },
    ];

    invokeMock.mockImplementation(async (cmd) => {
      if (cmd === 'get_items') {
        return mockItems;
      }
      if (cmd === 'reload_items') {
        return reloadedItems;
      }
      return undefined;
    });

    await act(async () => {
      root.render(<App />);
    });

    await act(async () => {
      await Promise.resolve();
    });

    // Limpa histórico de chamadas do mount inicial
    invokeMock.mockClear();

    const input = container.querySelector('input')!;

    // Pressiona Ctrl+R
    await act(async () => {
      input.dispatchEvent(new KeyboardEvent('keydown', { key: 'r', ctrlKey: true, bubbles: true }));
      await Promise.resolve();
    });

    // Deve ter chamado reload_items
    expect(invokeMock).toHaveBeenCalledWith('reload_items');

    // Valida que NÃO chamou get_items redundantemente
    const getItemsCalls = invokeMock.mock.calls.filter(([cmd]) => cmd === 'get_items');
    expect(getItemsCalls.length).toBe(0);

    // Valida que os itens da UI foram atualizados com o retorno de reload_items
    expect(container.textContent).toContain('Google Chrome');
    expect(container.textContent).not.toContain('Firefox');
  });
});
