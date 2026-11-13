//! Combina apps do sistema + comandos YAML em itens da palette e executa ações.

use std::collections::{HashMap, HashSet};

use crate::desktop;
use crate::user_commands::{self, CommandKind};
use crate::Item;

/// Ação executável associada a um item.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    App(String),
    Shell(String),
    Text(String),
    Url(String),
}

/// Alocador determinístico de IDs que garante unicidade mesmo na presença de colisões.
#[derive(Debug, Default)]
pub struct IdAllocator {
    used: HashSet<String>,
}

impl IdAllocator {
    pub fn new() -> Self {
        Self {
            used: HashSet::new(),
        }
    }

    pub fn allocate(&mut self, prefix: &str, candidate: &str) -> String {
        let clean = if candidate.is_empty() { "item" } else { candidate };
        let base = format!("{prefix}:{clean}");
        if self.used.insert(base.clone()) {
            return base;
        }

        let mut counter = 2;
        loop {
            let candidate_id = format!("{prefix}:{clean}-{counter}");
            if self.used.insert(candidate_id.clone()) {
                return candidate_id;
            }
            counter += 1;
        }
    }
}

pub fn slug(name: &str) -> String {
    let mut out = String::new();
    for c in name.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
        } else if !out.is_empty() && !out.ends_with('-') {
            out.push('-');
        }
    }
    out.trim_matches('-').to_string()
}

/// Monta o índice completo (apps + comandos) com IDs estritamente únicos na sessão.
pub fn collect_items() -> (Vec<Item>, HashMap<String, Action>) {
    let mut items = Vec::new();
    let mut actions: HashMap<String, Action> = HashMap::new();
    let mut allocator = IdAllocator::new();

    // Apps do sistema
    for app in desktop::index_applications() {
        let base = slug(&app.name);
        let id = allocator.allocate("app", &base);
        items.push(Item {
            id: id.clone(),
            name: app.name,
            description: app.comment.unwrap_or_default(),
            kind: "app".into(),
        });
        actions.insert(id, Action::App(desktop::clean_exec(&app.exec)));
    }

    // Comandos do usuário (shell / texto / url)
    if let Some(path) = user_commands::commands_path() {
        for (i, cmd) in user_commands::load_commands(&path).into_iter().enumerate() {
            let base = slug(&cmd.name);
            let candidate = if base.is_empty() {
                i.to_string()
            } else {
                base
            };
            let id = allocator.allocate("cmd", &candidate);
            let (kind, description, action) = match cmd.kind {
                CommandKind::Shell { cmd: c } => (
                    "shell",
                    c.clone(),
                    Action::Shell(c),
                ),
                CommandKind::Text { text } => (
                    "text",
                    "copiar para o clipboard".to_string(),
                    Action::Text(text),
                ),
                CommandKind::Url { url } => ("url", url.clone(), Action::Url(url)),
            };
            items.push(Item {
                id: id.clone(),
                name: cmd.name,
                description,
                kind: kind.into(),
            });
            actions.insert(id, action);
        }
    }

    (items, actions)
}

/// Valida URLs contra esquemas permitidos (whitelist estrita), proibindo flags e injeções.
pub fn validate_url(url: &str) -> Result<&str, String> {
    let trimmed = url.trim();
    if trimmed.is_empty() {
        return Err("URL não pode ser vazia".into());
    }
    if trimmed.starts_with('-') {
        return Err("URL não pode iniciar com hífen".into());
    }
    if trimmed.chars().any(|c| c.is_ascii_control() || c.is_whitespace()) {
        return Err("URL contém caracteres inválidos ou de controle".into());
    }

    let lower = trimmed.to_ascii_lowercase();
    let is_allowed = lower.starts_with("http://")
        || lower.starts_with("https://")
        || lower.starts_with("mailto:");

    if !is_allowed {
        return Err(format!("esquema de URL não permitido: “{trimmed}”"));
    }

    Ok(trimmed)
}

/// Thread reaper dedicada para ceifar processos filhos assincronamente sem reter recursos da UI.
pub fn reap_child(mut child: std::process::Child) {
    if let Err(e) = std::thread::Builder::new()
        .name("process-reaper".into())
        .spawn(move || {
            let _ = child.wait();
        })
    {
        eprintln!("aviso: falha ao spawnar thread reaper: {e}");
    }
}

/// Executa uma ação. Retorna feedback opcional para exibir na UI.
pub fn execute(action: Action) -> Result<String, String> {
    match action {
        Action::App(exec) | Action::Shell(exec) => spawn_sh(&exec).map(|_| String::new()),
        Action::Url(url) => open_url(&url).map(|_| String::new()),
        Action::Text(text) => copy_text(&text).map(|_| "Copiado!".to_string()),
    }
}

/// Roda comando via `sh -c` desacoplado e ceifado por thread dedicada.
fn spawn_sh(cmd: &str) -> Result<(), String> {
    use std::process::{Command, Stdio};
    let child = Command::new("sh")
        .arg("-c")
        .arg(cmd)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("falha ao executar “{cmd}”: {e}"))?;
    reap_child(child);
    Ok(())
}

/// Abre URL via `xdg-open` sem shell intermediário e sem delimitador `--` (incompatível com xdg-open).
fn open_url(url: &str) -> Result<(), String> {
    let safe_url = validate_url(url)?;
    use std::process::{Command, Stdio};
    let child = Command::new("xdg-open")
        .arg(safe_url)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("falha ao abrir URL “{safe_url}”: {e}"))?;
    reap_child(child);
    Ok(())
}

fn copy_text(text: &str) -> Result<(), String> {
    arboard::Clipboard::new()
        .and_then(|mut cb| cb.set_text(text.to_string()))
        .map_err(|e| format!("clipboard indisponível: {e}"))
}

/// Lê a hotkey de ~/.config/launcher/config.yaml.
pub fn load_hotkey() -> String {
    user_commands::load_hotkey()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slug_normaliza() {
        assert_eq!(slug("Firefox Web Browser"), "firefox-web-browser");
        assert_eq!(slug("  Vim  "), "vim");
        assert_eq!(slug("Ação/Especial!"), "a-o-especial");
    }

    #[test]
    fn test_url_safety() {
        // Aceita URLs legítimas
        assert!(validate_url("https://example.com").is_ok());
        assert!(validate_url("http://localhost:8080/dashboard").is_ok());
        assert!(validate_url("mailto:dev@example.com").is_ok());

        // Rejeita flags
        assert!(validate_url("--version").is_err());
        assert!(validate_url("-v").is_err());
        assert!(validate_url("-help").is_err());

        // Rejeita esquemas maliciosos
        assert!(validate_url("javascript:alert(1)").is_err());
        assert!(validate_url("file:///etc/passwd").is_err());
        assert!(validate_url("data:text/html,<script>alert(1)</script>").is_err());

        // Rejeita URLs vazias ou com espaços / caracteres de controle
        assert!(validate_url("").is_err());
        assert!(validate_url("   ").is_err());
        assert!(validate_url("https://example.com/foo bar").is_err());
        assert!(validate_url("https://example.com/\n-inject").is_err());
        assert!(validate_url("https://example.com/\0").is_err());
    }

    #[test]
    fn test_catalog_id_uniqueness() {
        let mut allocator = IdAllocator::new();

        // Cenário adversarial: itens homônimos e colisões preexistentes
        let id1 = allocator.allocate("app", "code-2");
        let id2 = allocator.allocate("app", "code");
        let id3 = allocator.allocate("app", "code");

        assert_eq!(id1, "app:code-2");
        assert_eq!(id2, "app:code");
        assert_eq!(id3, "app:code-3", "deve saltar colisão e sufixar -3");

        let mut actions: HashMap<String, Action> = HashMap::new();
        actions.insert(id1.clone(), Action::App("code-2-bin".into()));
        actions.insert(id2.clone(), Action::App("code-bin".into()));
        actions.insert(id3.clone(), Action::App("code-3-bin".into()));

        // Nenhuma entrada foi sobrescrita
        assert_eq!(actions.len(), 3);
        assert_eq!(actions.get(&id1), Some(&Action::App("code-2-bin".into())));
        assert_eq!(actions.get(&id2), Some(&Action::App("code-bin".into())));
        assert_eq!(actions.get(&id3), Some(&Action::App("code-3-bin".into())));
    }

    #[test]
    fn collect_items_nao_panic_sem_config() {
        let (items, actions) = collect_items();
        for item in &items {
            assert!(actions.contains_key(&item.id), "item {} sem ação", item.id);
        }
    }

    #[test]
    fn execute_texto_falha_graceful_sem_display() {
        match execute(Action::Text("teste".into())) {
            Ok(msg) => assert_eq!(msg, "Copiado!"),
            Err(e) => assert!(e.contains("clipboard")),
        }
    }
}
