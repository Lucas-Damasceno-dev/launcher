//! Parser de arquivos `.desktop` (freedesktop.org) e indexação de apps do sistema.

use std::collections::HashMap;
use std::path::PathBuf;

/// App extraído de um arquivo .desktop.
#[derive(Debug, Clone)]
pub struct DesktopApp {
    pub name: String,
    pub exec: String,
    pub comment: Option<String>,
}

/// Faz o parse do conteúdo de um arquivo .desktop.
/// Retorna None para entradas ocultas (NoDisplay/Hidden), não-Application ou inválidas.
pub fn parse_desktop(content: &str) -> Option<DesktopApp> {
    let mut in_entry = false;
    let mut name: Option<String> = None;
    let mut exec: Option<String> = None;
    let mut comment: Option<String> = None;
    let mut no_display = false;
    let mut hidden = false;
    let mut kind = String::new();

    for line in content.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            in_entry = line.eq_ignore_ascii_case("[desktop entry]");
            continue;
        }
        if !in_entry || line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some((key, value)) = line.split_once('=') {
            // chaves localizadas (Name[pt_BR]=…) são ignoradas de propósito
            match key.trim() {
                "Name" => {
                    if name.is_none() {
                        name = Some(value.trim().to_string());
                    }
                }
                "Exec" => exec = Some(value.trim().to_string()),
                "Comment" => comment = Some(value.trim().to_string()),
                "NoDisplay" => no_display = value.trim().eq_ignore_ascii_case("true"),
                "Hidden" => hidden = value.trim().eq_ignore_ascii_case("true"),
                "Type" => kind = value.trim().to_string(),
                _ => {}
            }
        }
    }

    if no_display || hidden {
        return None;
    }
    if !kind.is_empty() && kind != "Application" {
        return None;
    }
    Some(DesktopApp {
        name: name?,
        exec: exec?,
        comment,
    })
}

/// Tokeniza respeitando aspas simples/duplas e barras invertidas.
fn tokenize(s: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut cur = String::new();
    let mut quote: Option<char> = None;
    let mut escape = false;

    for c in s.chars() {
        if escape {
            cur.push(c);
            escape = false;
            continue;
        }
        match quote {
            Some(q) => {
                if c == q {
                    quote = None;
                } else if c == '\\' && q == '"' {
                    escape = true;
                } else {
                    cur.push(c);
                }
            }
            None => match c {
                '\'' | '"' => quote = Some(c),
                '\\' => escape = true,
                c if c.is_whitespace() => {
                    if !cur.is_empty() {
                        tokens.push(std::mem::take(&mut cur));
                    }
                }
                _ => cur.push(c),
            },
        }
    }
    if !cur.is_empty() {
        tokens.push(cur);
    }
    tokens
}

/// Remove field codes (%f %F %u %U %d %D %n %N %i %c %k %v %m) do Exec.
pub fn clean_exec(exec: &str) -> String {
    tokenize(exec)
        .into_iter()
        .filter(|t| {
            !(t.len() == 2
                && t.starts_with('%')
                && t.chars().nth(1).is_some_and(|c| c.is_ascii_alphabetic()))
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Indexa apps dos diretórios padrão freedesktop.
/// Diretórios do usuário têm precedência sobre os do sistema (mesmo nome de arquivo).
pub fn index_applications() -> Vec<DesktopApp> {
    let user_dir = dirs::data_dir().map(|d| d.join("applications"));
    let dirs: Vec<Option<PathBuf>> = vec![
        Some(PathBuf::from("/usr/share/applications")),
        Some(PathBuf::from("/usr/local/share/applications")),
        user_dir,
    ];

    let mut map: HashMap<String, DesktopApp> = HashMap::new();
    for dir in dirs.into_iter().flatten() {
        let entries = match std::fs::read_dir(&dir) {
            Ok(e) => e,
            Err(_) => continue,
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().is_some_and(|x| x == "desktop") {
                if let Ok(content) = std::fs::read_to_string(&path) {
                    if let Some(app) = parse_desktop(&content) {
                        let key = path
                            .file_name()
                            .unwrap_or_default()
                            .to_string_lossy()
                            .to_string();
                        map.insert(key, app);
                    }
                }
            }
        }
    }
    map.into_values().collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    const VALID: &str = r#"
[Desktop Entry]
Type=Application
Name=Firefox Web Browser
Name[pt_BR]=Navegador Firefox
Comment=Navegue na web
Exec=firefox %u
NoDisplay=false
"#;

    #[test]
    fn parse_valido() {
        let app = parse_desktop(VALID).expect("deve parsear");
        assert_eq!(app.name, "Firefox Web Browser");
        assert_eq!(app.exec, "firefox %u");
        assert_eq!(app.comment.as_deref(), Some("Navegue na web"));
    }

    #[test]
    fn parse_nodisplay_retorna_none() {
        let content = "[Desktop Entry]\nType=Application\nName=X\nExec=x\nNoDisplay=true\n";
        assert!(parse_desktop(content).is_none());
    }

    #[test]
    fn parse_hidden_retorna_none() {
        let content = "[Desktop Entry]\nType=Application\nName=X\nExec=x\nHidden=True\n";
        assert!(parse_desktop(content).is_none());
    }

    #[test]
    fn parse_tipo_errado_retorna_none() {
        let content = "[Desktop Entry]\nType=Link\nName=X\nURL=https://exemplo.com\n";
        assert!(parse_desktop(content).is_none());
    }

    #[test]
    fn parse_sem_exec_retorna_none() {
        let content = "[Desktop Entry]\nType=Application\nName=X\n";
        assert!(parse_desktop(content).is_none());
    }

    #[test]
    fn secao_errada_ignorada() {
        let content = "[Desktop Action new-window]\nName=Janela\nExec=firefox --new-window %u\n";
        assert!(parse_desktop(content).is_none());
    }

    #[test]
    fn clean_exec_remove_field_codes() {
        assert_eq!(clean_exec("firefox %u"), "firefox");
        assert_eq!(clean_exec("code %F"), "code");
        assert_eq!(clean_exec("vlc --started-from-file %U"), "vlc --started-from-file");
    }

    #[test]
    fn clean_exec_preserva_argumentos_normais() {
        assert_eq!(clean_exec("sh -c 'echo oi'"), "sh -c echo oi"); // aspas simples viram tokens
        assert_eq!(clean_exec("term --title \"Meu Terminal\""), "term --title Meu Terminal");
    }

    #[test]
    fn tokenize_respeita_aspas_com_espacos() {
        assert_eq!(tokenize(r#"a "b c" d"#), vec!["a", "b c", "d"]);
        assert_eq!(tokenize("'x y'"), vec!["x y"]);
    }

    #[test]
    fn index_nao_panic_em_dirs_ausentes() {
        // roda contra o sistema real; só garante que não panica
        let _ = index_applications();
    }

    #[test]
    fn parse_path_helper_inexistente() {
        // garante que Path helpers não quebram com paths estranhos
        let p = Path::new("/não/existe.desktop");
        assert!(p.extension().is_some_and(|x| x == "desktop"));
    }
}
