import { describe, expect, it } from 'vitest';
import { fuzzyFilter, fuzzyScore } from './fuzzy';

describe('fuzzyScore', () => {
  it('query vazia casa com tudo', () => {
    expect(fuzzyScore('', 'qualquer')).toBeGreaterThan(0);
  });

  it('casa subsequência fora de ordem', () => {
    expect(fuzzyScore('ffx', 'Firefox')).toBeGreaterThan(0);
  });

  it('rejeita quando não há subsequência', () => {
    expect(fuzzyScore('xyz', 'Firefox')).toBe(0);
  });

  it('prefixo exato rankeia melhor que match no meio', () => {
    const prefixo = fuzzyScore('fir', 'Firefox');
    const meio = fuzzyScore('ire', 'Firefox');
    expect(prefixo).toBeGreaterThan(meio);
  });

  it('início de palavra tem bônus', () => {
    const palavra = fuzzyScore('fox', 'Mozilla Firefox');
    const meio = fuzzyScore('oxi', 'Mozilla Firefox');
    expect(palavra).toBeGreaterThan(meio);
  });

  it('case insensitive', () => {
    expect(fuzzyScore('FIRE', 'firefox')).toBeGreaterThan(0);
  });

  it('alvo mais curto rankeia melhor para mesma query', () => {
    const curto = fuzzyScore('term', 'Terminal');
    const longo = fuzzyScore('term', 'GNOME Terminal Emulator');
    expect(curto).toBeGreaterThan(longo);
  });
});

describe('fuzzyFilter', () => {
  const items = ['Firefox', 'Files', 'Terminal', 'Vim'];

  it('filtra e ordena por score desc', () => {
    const out = fuzzyFilter(items, 'fi', (s) => s);
    // ambos são prefixo ("Fi…"); alvo mais curto rankeia melhor
    expect(out[0]).toBe('Files');
    expect(out[1]).toBe('Firefox');
    expect(out).not.toContain('Terminal');
  });

  it('query vazia preserva ordem original', () => {
    expect(fuzzyFilter(items, '', (s) => s)).toEqual(items);
  });

  it('nenhum match → lista vazia', () => {
    expect(fuzzyFilter(items, 'zzz', (s) => s)).toEqual([]);
  });
});
