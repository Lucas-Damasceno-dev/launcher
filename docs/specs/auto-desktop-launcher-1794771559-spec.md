# Especificação Técnica: Auditoria Adversarial de Segurança e Concorrência (desktop/launcher)

**ID da Tarefa:** `auto-desktop-launcher-1794771559`  
**Estágio:** Estágio 1 - Spec (Requisitos & Arquitetura)  
**Data:** 15 de Novembro de 2026  
**Workspace:** `/home/lucas/Documents/03_Desenvolvimento/code/projects/personal/portfolio/desktop/launcher`

---

## 1. Diagnóstico Adversarial & Evidências Empíricas

### 1.1 Vazamento de PIDs / Processos Zumbis (`src-tauri/src/executor.rs`)
- **Causa Raiz**: `spawn_sh` executa `Command::new("sh").arg("-c").arg(cmd).spawn()`, descarta a instância de `Child` sem `wait()`/`waitpid()`, assumindo incorretamente que o processo filho é reparentado ao init imediatamente.
- **Mecanismo**: Em sistemas POSIX/Linux, o filho permanece vinculado ao processo pai (`launcher`) enquanto este estiver vivo. Ao terminar, o filho entra no estado `State: Z (zombie)` na tabela de processos do kernel.
- **Impacto**: Esgotamento progressivo de PIDs e `task_struct` no kernel durante a sessão desktop.

### 1.2 Condição de Corrida & Desconexão Atômica (`src-tauri/src/lib.rs`)
- **Causa Raiz**: `AppState` fragmenta o estado em dois mutexes isolados: `Mutex<Vec<Item>>` e `Mutex<HashMap<String, Action>>`. Em `reload_items`, as travas são adquiridas em sequência.
- **Mecanismo**: Uma requisição concorrente de `execute_item` logo após a atualização de `items` consulta `actions` antes da segunda trava ser adquirida, retornando `item não encontrado: {id}`.
- **Impacto**: Falhas transitórias espúrias na UI sob recargas de catálogo; vulnerabilidade a travamento geral por Lock Poisoning com `.lock().unwrap()`.

### 1.3 Falha de Descoberta XDG em NixOS (`src-tauri/src/desktop.rs`)
- **Causa Raiz**: `index_applications()` hardcoda `/usr/share/applications` e `/usr/local/share/applications`, ignorando `$XDG_DATA_DIRS`.
- **Mecanismo**: No ambiente NixOS, `/usr/share/applications` não existe. Aplicativos do sistema residem em caminhos de `$XDG_DATA_DIRS` (`/run/current-system/sw/share/applications` e `~/.nix-profile/share/applications`).
- **Impacto**: O launcher falha silenciosamente e não localiza nenhum aplicativo do sistema no NixOS.

### 1.4 Corrupção de Quoting & Injeção de Argumentos (`src-tauri/src/desktop.rs`)
- **Causa Raiz**: `clean_exec` tokeniza via `tokenize` (que remove aspas) e concatena com `.join(" ")`.
- **Mecanismo**: Linhas como `Exec=app --title "Meu App"` viram `app --title Meu App`. Passado para `sh -c`, o shell quebra argumentos com espaços em tokens separados ou interpreta metacaracteres.
- **Impacto**: Aplicativos com caminhos ou argumentos contendo espaços falham ao iniciar.

### 1.5 Injeção de Opções em `open_url` (`src-tauri/src/executor.rs`)
- **Causa Raiz**: Ausência de validação de esquema de URL e de verificação contra prefixos de flags (`-`).
- **Mecanismo**: Passar `--help` ou flags ao `xdg-open` dispara funções do binário em vez de abrir URL.
- **Impacto**: Invocação imprópria de parâmetros do utilitário `xdg-open`.

### 1.6 Race Condition de Dupla Execução no Frontend (`src/App.tsx`)
- **Causa Raiz**: Ausência de trava de execução (`isExecutingRef`) em `run()`.
- **Mecanismo**: Pressionar `Enter` repetidamente dispara múltiplas invocações concorrentes de `execute_item`.
- **Impacto**: Execução duplicada de comandos com efeitos colaterais.

### 1.7 Não-Determinismo de Ordem & IDs Instáveis (`src-tauri/src/desktop.rs`)
- **Causa Raiz**: `index_applications` retorna `map.into_values().collect()` a partir de `HashMap` com SipHash aleatório.
- **Mecanismo**: Ordem de iteração arbitrária altera posições e atribuição de IDs sufixados (`-2`, `-3`) a cada reload.
- **Impacto**: Perda de estabilidade de IDs entre recargas da aplicação.

---

## 2. Plano Cirúrgico de Implementação (Quality Gate de 4 Estágios)

### Estágio 1: Especificação & Arquitetura (Concluído)
- Mapeamento estrito das vulnerabilidades, modelagem dos testes e desenho da arquitetura unificada.

### Estágio 2: Criação de Testes Automatizados Anti-Regressão
- Implementar testes unitários e de integração em `src-tauri/src/` e `src/`:
  1. `test_reap_zombie_process`: Garante que processos filhos disparados por `spawn_sh` são reapeados sem deixar estado `Z` no `/proc`.
  2. `test_atomic_catalog_consistency`: Valida que `items` e `actions` são atualizados e lidos de forma indivisível sob concorrência.
  3. `test_xdg_data_dirs_resolution`: Valida parsing de `$XDG_DATA_DIRS` com precedência correta do diretório do usuário sobre o sistema.
  4. `test_clean_exec_quoting_preservation`: Valida que caminhos e argumentos com espaços mantêm quoting íntegro ao passar pelo shell.
  5. `test_open_url_validation`: Valida rejeição de flags (`-`) e restrição de esquemas permitidos (`http`, `https`, `mailto`).
  6. `test_deterministic_ordering`: Valida ordenação determinística de apps por nome/slug estável.
  7. Vitest em `src/App.test.tsx`: Valida trava de debounce/isExecuting prevenindo invocação concorrente múltipla.

### Estágio 3: Patch Cirúrgico de Código
1. `src-tauri/src/executor.rs`:
   - Em `spawn_sh`: delegar o `child` para thread de colheita desacoplada (`std::thread::spawn(move || { let _ = child.wait(); })`), eliminando zombies no kernel.
   - Em `open_url`: adicionar validação defensiva contra flags iniciadas por `-` e validar esquemas seguros (`http`, `https`, `mailto`), invocando com separador `--`.
2. `src-tauri/src/lib.rs`:
   - Unificar `AppState` em estrutura única `Catalog { items: Vec<Item>, actions: HashMap<String, Action> }` encapsulada em `RwLock<Catalog>` com proteção contra poisoning.
3. `src-tauri/src/desktop.rs`:
   - Implementar leitura de `$XDG_DATA_DIRS` (com fallback padrão) garantindo cobertura total de apps em NixOS.
   - Ajustar `clean_exec` para preservar aspas necessárias em tokens com espaço ou metacaracteres.
   - Ordenar o resultado de `index_applications` deterministicamente por chave/nome.
4. `src/App.tsx`:
   - Adicionar trava de concorrência (`isExecutingRef`) no manipulador de execução e remover requisição redundante `load()` após `reload_items`.

### Estágio 4: Validação & Quality Gate
- Executar e validar sem falhas:
  1. `cargo test --lib --bins --manifest-path src-tauri/Cargo.toml`
  2. `npm test` (Vitest)
  3. Script de verificação de processo zumbi no `/proc`
