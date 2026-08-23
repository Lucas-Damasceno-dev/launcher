export type ItemKind = 'app' | 'shell' | 'text' | 'url';

/** Item exibido na palette (vindo do backend Rust). */
export interface Item {
  id: string;
  name: string;
  description: string;
  kind: ItemKind;
}
