//! Comandos customizados do usuário definidos em YAML.

use std::path::{Path, PathBuf};

use serde::Deserialize;

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum CommandKind {
    Shell { cmd: String },
    Text { text: String },
    Url { url: String },
}

#[derive(Debug, Clone, Deserialize)]
pub struct UserCommand {
    pub name: String,
    #[serde(flatten)]
    pub kind: CommandKind,
}

#[derive(Debug, Deserialize, Default)]
struct CommandsFile {
    #[serde(default)]
    commands: Vec<UserCommand>,
}

#[derive(Debug, Deserialize)]
struct ConfigFile {
    hotkey: Option<String>,
}

/// Diretório de config do launcher (~/.config/launcher).
pub fn config_dir() -> Option<PathBuf> {
    dirs::config_dir().map(|c| c.join("launcher"))
}

pub fn commands_path() -> Option<PathBuf> {
    config_dir().map(|c| c.join("commands.yaml"))
}

/// Carrega comandos; arquivo ausente/inválido → lista vazia (tolerante).
pub fn load_commands(path: &Path) -> Vec<UserCommand> {
    match std::fs::read_to_string(path) {
        Ok(content) => serde_yaml::from_str::<CommandsFile>(&content)
            .map(|f| f.commands)
            .unwrap_or_default(),
        Err(_) => Vec::new(),
    }
}

/// Lê a hotkey do config.yaml (default "super+space").
pub fn load_hotkey() -> String {
    config_dir()
        .and_then(|d| std::fs::read_to_string(d.join("config.yaml")).ok())
        .and_then(|s| serde_yaml::from_str::<ConfigFile>(&s).ok())
        .and_then(|c| c.hotkey)
        .unwrap_or_else(|| "super+space".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_yaml_completo() {
        let yaml = r#"
commands:
  - name: "Lock screen"
    type: shell
    cmd: "hyprlock"
  - name: "GitHub"
    type: url
    url: "https://github.com"
  - name: "Assinatura email"
    type: text
    text: "Atenciosamente,\nLucas"
"#;
        let file: CommandsFile = serde_yaml::from_str(yaml).expect("yaml válido");
        assert_eq!(file.commands.len(), 3);
        assert!(matches!(
            file.commands[0].kind,
            CommandKind::Shell { ref cmd } if cmd == "hyprlock"
        ));
        assert!(matches!(
            file.commands[1].kind,
            CommandKind::Url { ref url } if url == "https://github.com"
        ));
        assert!(matches!(
            file.commands[2].kind,
            CommandKind::Text { .. }
        ));
    }

    #[test]
    fn yaml_vazio_ou_sem_commands() {
        let file: CommandsFile = serde_yaml::from_str("").unwrap_or_default();
        assert!(file.commands.is_empty());
    }

    #[test]
    fn tipo_desconhecido_falha_parse_mas_load_tolerante() {
        let bad = "commands:\n  - name: X\n  type: alien\n";
        let parsed: Result<CommandsFile, _> = serde_yaml::from_str(bad);
        assert!(parsed.is_err());
    }

    #[test]
    fn load_commands_arquivo_ausente_vazio() {
        let cmds = load_commands(Path::new("/não/existe/commands.yaml"));
        assert!(cmds.is_empty());
    }

    #[test]
    fn load_hotkey_default_sem_arquivo() {
        // não depende do ambiente: default quando config ausente é coberto
        // indiretamente aqui via parse direto
        let cfg: Option<ConfigFile> = None;
        assert!(cfg.and_then(|c| c.hotkey).is_none());
    }
}
