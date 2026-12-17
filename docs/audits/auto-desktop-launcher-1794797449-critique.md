# Crítica Socrática e Red Team de Arquitetura (Estágio 2)

**Tarefa ID:** `auto-desktop-launcher-1794797449`  
**Título:** [Autopilot Audit] Varredura Adversarial de Segurança e Concorrência em desktop/launcher  
**Data:** 16 de Novembro de 2026  
**Estágio:** 2 - Critique & Red Team Review  
**Status:** [VEREDICTO: APROVADO]  

---

## 1. Avaliação Adversarial dos Vetores e Proposta da Spec

A especificação proposta em `docs/specs/auto-desktop-launcher-1794771559-spec.md` diagnostica com precisão os gargalos críticos do launcher. Contudo, a análise de Red Team e testes empíricos revelaram falhas pontuais e premissas que devem ser corrigidas na implementação.

### 1.1 Incompatibilidade Crítica: `xdg-open` não aceita `--`
- **Premissa da Spec**: Invocar `xdg-open` com o separador `--` para neutralizar flags como `--help`.
- **Falha Empírica Identificada**: Em conformidade com o script padrão do Freedesktop, `xdg-open` faz parsing manual de opções (`case "$parm" in -*)`) e trata explicitamente `--` como opção inválida: `xdg-open: unexpected option '--'`.
- **Correção Mandatória**:
  - Rejeitar URLs que se iniciem por `-` ou whitespace.
  - Validar estritamente o esquema (`http://`, `https://`, `mailto:`).
  - Invocar diretamente `Command::new("xdg-open").arg(url)` sem `--` e sem intermediar via shell `sh -c`.

### 1.2 Regressão no Teste Existente `clean_exec_preserva_argumentos_normais`
- **Premissa da Spec**: Preservar quoting em `clean_exec` para evitar quebra de argumentos em `sh -c`.
- **Conflito Identificado**: A linha 164 de `src-tauri/src/desktop.rs` possui um teste ativo que valida o comportamento antigo (e incorreto) de decapagem de aspas (`assert_eq!(clean_exec("term --title \"Meu Terminal\""), "term --title Meu Terminal")`).
- **Ação Mandatória**: O teste existente DEVE ser atualizado para assertar o quoting preservado (`"term --title 'Meu Terminal'"` ou `"term --title \"Meu Terminal\""`), caso contrário o suite `cargo test` quebrará no Estágio 3.

### 1.3 Vazamento de Sinais em Processos Filhos (`spawn_sh`)
- **Premissa da Spec**: Usar `std::thread::spawn(move || { let _ = child.wait(); })` para colheita de zumbis.
- **Vulnerabilidade Residual**: Sem isolamento de grupo de processo, sinais de terminal (`SIGINT`, `SIGHUP`) entregues ao processo do launcher podem propagar para os filhos GUI.
- **Recomendação**: Utilizar `std::os::unix::process::CommandExt::process_group(0)` ao instanciar o `Command`, desacoplando completamente a sessão dos apps lançados.

### 1.4 Janela de Contenção e Bloqueio em `execute_item`
- **Premissa da Spec**: Unificar `items` e `actions` em `RwLock<Catalog>`.
- **Risco de Concorrência**: Se o `RwLockGuard` de leitura for mantido durante a execução de `executor::execute(action)`, comandos lentos (acesso a clipboard ou invocação externa) bloqueiam aquisições de escrita em `reload_items`.
- **Recomendação**: Delimitar a aquisição do lock a um escopo fechado, clonando o `Action` e liberando o lock antes de executar a ação.

### 1.5 Precedência XDG Determinística
- **Premissa da Spec**: Integrar `$XDG_DATA_DIRS`.
- **Garantia de Precedência**: A ordem deve ser estrita: `$XDG_DATA_HOME/applications` (ou `~/.local/share/applications`) > `$XDG_DATA_DIRS` (da esquerda para a direita). O algoritmo deve usar `map.entry(key).or_insert(app)` a partir da lista ordenada por prioridade (ou iterar da menor para a maior prioridade com `insert`).

### 1.6 Trava Reentrante no Frontend (`App.tsx`)
- **Premissa da Spec**: Implementar `isExecutingRef` para prevenir double Enter.
- **Correção Mandatória**: O reset de `isExecutingRef.current = false` DEVE obrigatoriamente estar dentro de um bloco `finally`. Em caso de erro na IPC `invoke`, a ausência de `finally` travaria a interface indefinidamente.

---

## 2. Recomendações de Implementação para o Estágio 3

1. **`src-tauri/src/executor.rs`**:
   - `spawn_sh`: configurar `process_group(0)` e colher child em background thread.
   - `open_url`: validar prefixo (`-`) e esquemas permitidos (`http`, `https`, `mailto`), chamando `Command::new("xdg-open").arg(url)` diretamente sem `--`.
2. **`src-tauri/src/desktop.rs`**:
   - Atualizar `clean_exec` para re-cotar tokens com whitespace/metacaracteres.
   - Atualizar o teste unitário existente `clean_exec_preserva_argumentos_normais`.
   - Implementar resolução ordenada de `$XDG_DATA_DIRS` com precedência de usuário.
   - Ordenar retorno de `index_applications` deterministicamente por `(app.name.to_lowercase(), key)`.
3. **`src-tauri/src/lib.rs`**:
   - Criar struct `Catalog { items: Vec<Item>, actions: HashMap<String, Action> }`.
   - Encapsular em `RwLock<Catalog>` com poison recovery (`unwrap_or_else(|e| e.into_inner())`).
   - Liberar guard antes de chamar `executor::execute`.
4. **`src/App.tsx`**:
   - Adicionar trava de execução com `isExecutingRef` e `try/finally`.
   - Limpar chamada redundante `.then(load)` no handler de recarga (`Ctrl+R`).

---

## 3. Veredicto Final

A especificação é robusta, ataca as causas raízes reais do sistema e apresenta alta viabilidade técnica com as correções acima aplicadas.

[VEREDICTO: APROVADO]
