# Launcher — palette de apps e comandos com hotkey global

Launcher estilo Raycast/Ulauncher para Linux: hotkey global abre uma janela
flutuante central; digite para filtrar apps do sistema e comandos customizados;
Enter executa.

## Funcionalidades

- **Apps do sistema**: indexa `.desktop` de `/usr/share/applications`,
  `/usr/local/share/applications` e `~/.local/share/applications` (diretório do
  usuário tem precedência). Ignora entradas `NoDisplay`/`Hidden` e não-Application.
- **Comandos customizados** (`~/.config/launcher/commands.yaml`):
  - `shell` — executa comando via `sh -c`
  - `text` — copia texto para o clipboard (com toast "Copiado!")
  - `url` — abre no navegador padrão (xdg-open)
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
