//! Combina apps do sistema + comandos YAML em itens da palette e executa ações.

use std::collections::HashMap;

use crate::desktop;
use crate::user_commands::{self, CommandKind};
use crate::Item;

/// Ação executável associada a um item.
#[derive(Debug, Clone)]
pub enum Action {
    App(String),
    Shell(String),
    Text(String),
    Url(String),
}

fn slug(name: &str) -> String {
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

/// Monta o índice completo (apps + comandos) com ids estáveis na sessão.
pub fn collect_items() -> (Vec<Item>, HashMap<String, Action>) {
    let mut items = Vec::new();
    let mut actions: HashMap<String, Action> = HashMap::new();
    let mut used_ids: HashMap<String, usize> = HashMap::new();

    // Apps do sistema
    for app in desktop::index_applications() {
        let base = slug(&app.name);
        let n = used_ids.entry(base.clone()).or_insert(0);
        *n += 1;
        let id = if *n == 1 {
            format!("app:{base}")
        } else {
            format!("app:{base}-{n}")
        };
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
            let id = format!("cmd:{i}");
            let (kind, description, action) = match cmd.kind {
                CommandKind::Shell { cmd } => (
                    "shell",
                    cmd.clone(),
                    Action::Shell(cmd),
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

/// Executa uma ação. Retorna feedback opcional para exibir na UI.
pub fn execute(action: Action) -> Result<String, String> {
    match action {
        Action::App(exec) | Action::Shell(exec) => spawn_sh(&exec).map(|_| String::new()),
        Action::Url(url) => open_url(&url).map(|_| String::new()),
        Action::Text(text) => copy_text(&text).map(|_| "Copiado!".to_string()),
    }
}

/// Roda comando via `sh -c` desacoplado (não morre com o launcher).
fn spawn_sh(cmd: &str) -> Result<(), String> {
    use std::process::{Command, Stdio};
    Command::new("sh")
        .arg("-c")
        .arg(cmd)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(|_| ()) // child segue órfão reparentado ao init — intencional
        .map_err(|e| format!("falha ao executar “{cmd}”: {e}"))
}

fn shell_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', r"'\''"))
}

fn open_url(url: &str) -> Result<(), String> {
    spawn_sh(&format!("xdg-open {}", shell_quote(url)))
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
    fn shell_quote_seguro() {
        assert_eq!(shell_quote("https://x.com/a?b=1"), "'https://x.com/a?b=1'");
        assert_eq!(shell_quote("it's"), r"'it'\''s'");
    }

    #[test]
    fn collect_items_nao_panic_sem_config() {
        // roda no ambiente real; garante robustez quando commands.yaml não existe
        let (items, actions) = collect_items();
        for item in &items {
            assert!(actions.contains_key(&item.id), "item {} sem ação", item.id);
        }
    }

    #[test]
    fn execute_texto_falha_graceful_sem_display() {
        // em headless clipboard falha com erro claro (não panica)
        match execute(Action::Text("teste".into())) {
            Ok(msg) => assert_eq!(msg, "Copiado!"),
            Err(e) => assert!(e.contains("clipboard")),
        }
    }
}
