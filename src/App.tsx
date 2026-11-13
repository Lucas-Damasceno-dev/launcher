import { useEffect, useMemo, useRef, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { fuzzyFilter } from './fuzzy';
import type { Item, ItemKind } from './types';

const KIND_BADGE: Record<ItemKind, string> = {
  app: 'APP',
  shell: 'SH',
  text: 'TXT',
  url: 'URL',
};

const BADGE_STYLE: Record<ItemKind, string> = {
  app: 'bg-sky-500/15 text-sky-300 border-sky-500/30',
  shell: 'bg-emerald-500/15 text-emerald-300 border-emerald-500/30',
  text: 'bg-amber-500/15 text-amber-300 border-amber-500/30',
  url: 'bg-violet-500/15 text-violet-300 border-violet-500/30',
};

export default function App() {
  const [items, setItems] = useState<Item[]>([]);
  const [query, setQuery] = useState('');
  const [sel, setSel] = useState(0);
  const [toast, setToast] = useState('');
  const inputRef = useRef<HTMLInputElement>(null);
  const isExecutingRef = useRef(false);

  const results = useMemo(
    () => fuzzyFilter(items, query, (i) => i.name),
    [items, query],
  );

  function load() {
    invoke<Item[]>('get_items')
      .then(setItems)
      .catch((e) => setToast(String(e)));
  }

  useEffect(load, []);
  useEffect(() => setSel(0), [query]);
  useEffect(() => inputRef.current?.focus(), []);

  async function run(item: Item) {
    if (isExecutingRef.current) return;
    isExecutingRef.current = true;
    try {
      const feedback = await invoke<string>('execute_item', { id: item.id });
      if (feedback) {
        // ação sem troca de contexto (ex.: copiar texto): mostra toast antes de fechar
        setToast(feedback);
        setTimeout(() => invoke('hide_window').catch(() => {}), 650);
      } else {
        setQuery('');
        await invoke('hide_window');
      }
    } catch (e) {
      setToast(String(e));
      setTimeout(() => setToast(''), 1500);
    } finally {
      isExecutingRef.current = false;
    }
  }

  function onKeyDown(e: React.KeyboardEvent) {
    if (e.key === 'ArrowDown') {
      e.preventDefault();
      setSel((s) => Math.min(s + 1, results.length - 1));
    } else if (e.key === 'ArrowUp') {
      e.preventDefault();
      setSel((s) => Math.max(s - 1, 0));
    } else if (e.key === 'Enter' && results[sel]) {
      void run(results[sel]);
    } else if (e.key === 'Escape') {
      void invoke('hide_window');
    } else if (e.ctrlKey && e.key.toLowerCase() === 'r') {
      e.preventDefault();
      invoke<Item[]>('reload_items')
        .then(setItems)
        .catch(() => {});
    }
  }

  return (
    <div className="flex h-full flex-col bg-[#0b0b10] text-neutral-200">
      {/* Input */}
      <div className="flex items-center gap-3 border-b border-white/10 px-4 py-3">
        <span className="select-none text-lg text-neutral-500">›</span>
        <input
          ref={inputRef}
          value={query}
          onChange={(e) => setQuery(e.target.value)}
          onKeyDown={onKeyDown}
          placeholder="Buscar apps e comandos…"
          spellCheck={false}
          autoComplete="off"
          className="w-full bg-transparent text-base outline-none placeholder:text-neutral-600"
        />
        {query && (
          <button
            onClick={() => setQuery('')}
            className="text-xs text-neutral-500 hover:text-neutral-300"
            title="Limpar"
          >
            esc do filtro ✕
          </button>
        )}
      </div>

      {/* Resultados */}
      <ul className="flex-1 overflow-y-auto py-1">
        {results.length === 0 && (
          <li className="px-4 py-6 text-center text-sm text-neutral-600">
            Nenhum resultado{query ? ` para “${query}”` : ''}. Ctrl+R recarrega o índice.
          </li>
        )}
        {results.map((item, i) => (
          <li key={item.id}>
            <button
              onClick={() => void run(item)}
              onMouseEnter={() => setSel(i)}
              className={`flex w-full items-center gap-3 px-4 py-2 text-left ${
                i === sel ? 'bg-white/10' : ''
              }`}
            >
              <span
                className={`shrink-0 rounded border px-1.5 py-0.5 font-mono text-[10px] tracking-wide ${BADGE_STYLE[item.kind]}`}
              >
                {KIND_BADGE[item.kind]}
              </span>
              <span className="min-w-0 flex-1 truncate text-sm font-medium">
                {item.name}
              </span>
              {item.description && (
                <span className="hidden max-w-[45%] truncate text-xs text-neutral-500 sm:block">
                  {item.description}
                </span>
              )}
            </button>
          </li>
        ))}
      </ul>

      {/* Rodapé */}
      <div className="flex items-center justify-between border-t border-white/10 px-4 py-1.5 text-[11px] text-neutral-600">
        <span>↑↓ navegar · Enter executar · Esc fechar</span>
        <span>{items.length} itens</span>
      </div>

      {/* Toast */}
      {toast && (
        <div className="pointer-events-none absolute inset-x-0 bottom-12 flex justify-center">
          <div className="rounded-md border border-emerald-500/30 bg-emerald-500/15 px-3 py-1.5 text-sm text-emerald-200 shadow-lg">
            {toast}
          </div>
        </div>
      )}
    </div>
  );
}
