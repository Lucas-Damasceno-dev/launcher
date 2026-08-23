/**
 * Fuzzy matching por subsequência com bônus de prefixo e início de palavra.
 * Score 0 = não casa. Query vazia = tudo casa (ordem original preservada).
 */
export function fuzzyScore(query: string, target: string): number {
  const q = query.toLowerCase().trim();
  const t = target.toLowerCase();
  if (!q) return 1;

  let qi = 0;
  let score = 0;
  let consecutive = 0;

  for (let ti = 0; ti < t.length && qi < q.length; ti++) {
    if (t[ti] === q[qi]) {
      consecutive++;
      let pts = 1 + consecutive;
      // início de palavra (após separador ou no começo)
      if (ti === 0 || /[\s\-_/.()[\]]/.test(t[ti - 1] ?? '')) pts += 3;
      // prefixo exato
      if (qi === 0 && ti === 0) pts += 5;
      score += pts;
      qi++;
    } else {
      consecutive = 0;
    }
  }

  // não consumiu toda a query → não casa
  if (qi < q.length) return 0;

  // alvos mais curtos rankeiam melhor
  return (score / t.length) * 10;
}

export function fuzzyFilter<T>(items: T[], query: string, key: (item: T) => string): T[] {
  if (!query.trim()) return [...items];
  return items
    .map((item) => ({ item, score: fuzzyScore(query, key(item)) }))
    .filter((x) => x.score > 0)
    .sort((a, b) => b.score - a.score)
    .map((x) => x.item);
}
