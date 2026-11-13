# Launcher — palette de apps e comandos com hotkey global

Launcher estilo Raycast/Ulauncher para Linux: hotkey global abre uma janela
flutuante central; digite para filtrar apps do sistema e comandos customizados;
Enter executa.

## Funcionalidades

- **Apps do sistema**: indexa `.desktop` respeitando a precedência estrita do padrão XDG
  (`$XDG_DATA_HOME/applications` > cada `$XDG_DATA_DIRS/applications` na ordem declarada > fallbacks do sistema).
  Ignora entradas `NoDisplay`/`Hidden` e não-Application. Argumentos e caminhos com espaços são preservados
  com quoting seguro (`quote_shell_arg`) e field codes (`%[a-zA-Z]`) são higienizados.
- **Comandos customizados** (`~/.config/launcher/commands.yaml`):
  - `shell` — executa comando via `sh -c` desacoplado, com ceifador de processos em thread dedicada (`process-reaper`) para prevenir zumbis
  - `text` — copia texto para o clipboard (com toast "Copiado!")
  - `url` — validação por whitelist estrita (`http://`, `https://`, `mailto:`), rejeitando injeções e flags, abrindo via `xdg-open` direto sem delimitador `--`
- **Concorrência e Resiliência**:
  - Backend com catálogo unificado em `RwLock<Catalog>` tolerante a envenenamento (`poison recovery`), liberando o lock imediatamente antes de qualquer execução para evitar contenção de IPC.
  - Alocador determinístico de IDs que previne colisões e sobrescritas em itens homônimos via sufixação incremental (`-2`, `-3`).
  - Frontend com proteção contra reentrância em rajadas de `Enter` via `isExecutingRef` com desbloqueio em `finally`, e ciclo único de IPC no `Ctrl+R`.
- **Fuzzy search** client-side com bônus de prefixo/início de palavra.
- **Hotkey global configurável** (default `super+space`) em
  `~/.config/launcher/config.yaml`.
- Janela sem decorações, sempre no topo, esconde ao perder foco ou `Esc`.
- `Ctrl+R` na palette recarrega o índice.

## Stack

- **Frontend**: React 19 + Vite 6 + Tailwind CSS v4 + Vitest
- **Backend**: Tauri v2 (Rust) + plugin global-shortcut + arboard (clipboard)
- Ícones reaproveitados do DiagramCraft (irmão no portfolio)

## Desenvolvimento

```bash
make install   # npm install
make desktop   # roda app completo em modo dev (Tauri + Vite)
make build     # build frontend (tsc + vite)
make bundle    # instalador produção (tauri build)
make test      # vitest (fuzzy)
make check     # cargo check + cargo test (parser .desktop, YAML, executor)
```

## Configuração

`~/.config/launcher/config.yaml`:

```yaml
hotkey: "super+space"   # formato aceito pelo tauri-plugin-global-shortcut
```

`~/.config/launcher/commands.yaml`:

```yaml
commands:
  - name: "Lock screen"
    type: shell
    cmd: "hyprlock"
  - name: "GitHub"
    type: url
    url: "https://github.com"
  - name: "Assinatura email"
    type: text
    text: |
      Atenciosamente,
      Lucas
```

Arquivo ausente ou inválido → apenas apps do sistema aparecem (tolerante).

## Limitações conhecidas

- **Wayland**: hotkey global depende do compositor (X11 é o caminho mais
  confiável; em Hyprland/Sway use `bind = SUPER, Space, exec` alternativo).
- Ícones dos apps não são resolvidos (badge por tipo: APP/SH/TXT/URL) — roadmap v1.1.
- `--watch` de commands.yaml não existe; use `Ctrl+R`.

## Estrutura

```
src/                  # frontend React (palette, fuzzy)
  fuzzy.ts            # scoring subsequência
src-tauri/
  src/lib.rs          # setup Tauri, comandos IPC, hotkey, hide-on-blur
  src/desktop.rs      # parser .desktop + clean_exec (field codes)
  src/user_commands.rs# commands.yaml / config.yaml
  src/executor.rs     # índice + execução (sh -c, xdg-open, arboard)
```

## Convenções

- Docs/comentários em português; identificadores em inglês.
- Docker não se aplica (app desktop nativo).
