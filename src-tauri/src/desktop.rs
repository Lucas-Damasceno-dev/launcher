//! Parser de arquivos `.desktop` (freedesktop.org) e indexação de apps do sistema.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// App extraído de um arquivo .desktop.
#[derive(Debug, Clone, PartialEq, Eq)]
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

/// Escapa argumentos de linha de comando para execução segura via shell.
pub fn quote_shell_arg(s: &str) -> String {
    if s.is_empty() {
        return "''".to_string();
    }
    if s.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '/' | '-' | '=' | ':')) {
        s.to_string()
    } else {
        format!("'{}'", s.replace('\'', r"'\''"))
    }
}

/// Remove field codes (%f %F %u %U %d %D %n %N %i %c %k %v %m) do Exec e cita tokens com segurança.
pub fn clean_exec(exec: &str) -> String {
    tokenize(exec)
        .into_iter()
        .filter(|t| {
            !(t.len() == 2
                && t.starts_with('%')
                && t.chars().nth(1).is_some_and(|c| c.is_ascii_alphabetic()))
        })
        .map(|t| {
            if t == "%%" {
                quote_shell_arg("%")
            } else {
                quote_shell_arg(&t)
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Resolve a lista de diretórios de aplicações respeitando a precedência estrita do padrão XDG:
/// $XDG_DATA_HOME/applications > cada $XDG_DATA_DIRS/applications (ordem declarada) > fallbacks do sistema.
pub fn get_xdg_application_dirs(
    xdg_data_home: Option<&std::ffi::OsStr>,
    xdg_data_dirs: Option<&std::ffi::OsStr>,
    home_dir: Option<&Path>,
) -> Vec<PathBuf> {
    let mut dirs = Vec::new();

    // 1. $XDG_DATA_HOME ou fallback $HOME/.local/share
    if let Some(data_home) = xdg_data_home.filter(|s| !s.is_empty()) {
        dirs.push(PathBuf::from(data_home).join("applications"));
    } else if let Some(home) = home_dir {
        dirs.push(home.join(".local/share/applications"));
    }

    // 2. $XDG_DATA_DIRS na ordem declarada, ou fallback /usr/local/share:/usr/share
    if let Some(data_dirs) = xdg_data_dirs.filter(|s| !s.is_empty()) {
        for part in std::env::split_paths(data_dirs) {
            if !part.as_os_str().is_empty() {
                dirs.push(part.join("applications"));
            }
        }
    } else {
        dirs.push(PathBuf::from("/usr/local/share/applications"));
        dirs.push(PathBuf::from("/usr/share/applications"));
    }

    dirs
}

/// Indexa apps dos diretórios fornecidos respeitando a ordem de precedência.
/// Itens de diretórios anteriores têm precedência e não são sobrescritos.
pub fn index_applications_from_dirs(dirs: &[PathBuf]) -> Vec<DesktopApp> {
    let mut map: HashMap<String, DesktopApp> = HashMap::new();
    for dir in dirs {
        let entries = match std::fs::read_dir(dir) {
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
                        // Precedência estrita: insere apenas se ainda não existir
                        map.entry(key).or_insert(app);
                    }
                }
            }
        }
    }
    map.into_values().collect()
}

/// Indexa apps dos diretórios padrão freedesktop com resolução dinâmica de precedência.
pub fn index_applications() -> Vec<DesktopApp> {
    let dirs = get_xdg_application_dirs(
        std::env::var_os("XDG_DATA_HOME").as_deref(),
        std::env::var_os("XDG_DATA_DIRS").as_deref(),
        dirs::home_dir().as_deref(),
    );
    index_applications_from_dirs(&dirs)
}

#[cfg(test)]
mod tests {
    use super::*;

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
    fn test_clean_exec_quoting() {
        // Strip de field codes %[a-zA-Z]
        assert_eq!(clean_exec("firefox %u"), "firefox");
        assert_eq!(clean_exec("code %F"), "code");
        assert_eq!(clean_exec("vlc --started-from-file %U"), "vlc --started-from-file");

        // Preservação de caminhos com espaços
        assert_eq!(
            clean_exec(r#""/opt/My App/bin/launcher" %u"#),
            "'/opt/My App/bin/launcher'"
        );

        // Preservação de argumentos compostos com aspas e espaços
        assert_eq!(
            clean_exec(r#"term --title "Meu Terminal""#),
            "term --title 'Meu Terminal'"
        );
        assert_eq!(
            clean_exec("sh -c 'echo oi'"),
            "sh -c 'echo oi'"
        );
    }

    #[test]
    fn tokenize_respeita_aspas_com_espacos() {
        assert_eq!(tokenize(r#"a "b c" d"#), vec!["a", "b c", "d"]);
        assert_eq!(tokenize("'x y'"), vec!["x y"]);
    }

    #[test]
    fn test_xdg_precedence_ordering() {
        use std::ffi::OsStr;

        // 1. Ordem quando XDG_DATA_HOME e XDG_DATA_DIRS estão definidos
        let home = Path::new("/home/user");
        let dirs = get_xdg_application_dirs(
            Some(OsStr::new("/custom/data/home")),
            Some(OsStr::new("/opt/share:/usr/local/share")),
            Some(home),
        );
        assert_eq!(
            dirs,
            vec![
                PathBuf::from("/custom/data/home/applications"),
                PathBuf::from("/opt/share/applications"),
                PathBuf::from("/usr/local/share/applications"),
            ]
        );

        // 2. Fallback quando variáveis estão ausentes
        let fallback_dirs = get_xdg_application_dirs(None, None, Some(home));
        assert_eq!(
            fallback_dirs,
            vec![
                PathBuf::from("/home/user/.local/share/applications"),
                PathBuf::from("/usr/local/share/applications"),
                PathBuf::from("/usr/share/applications"),
            ]
        );

        // 3. Teste de precedência funcional em diretórios temporários
        let temp_dir = std::env::temp_dir().join("launcher_xdg_test");
        let user_apps = temp_dir.join("user/applications");
        let sys_apps = temp_dir.join("sys/applications");
        let _ = std::fs::remove_dir_all(&temp_dir);
        std::fs::create_dir_all(&user_apps).unwrap();
        std::fs::create_dir_all(&sys_apps).unwrap();

        // Cria o mesmo app em ambos os diretórios com execs distintos
        let desktop_user = "[Desktop Entry]\nType=Application\nName=Editor\nExec=user-editor\n";
        let desktop_sys = "[Desktop Entry]\nType=Application\nName=Editor\nExec=sys-editor\n";

        std::fs::write(user_apps.join("editor.desktop"), desktop_user).unwrap();
        std::fs::write(sys_apps.join("editor.desktop"), desktop_sys).unwrap();

        let loaded = index_applications_from_dirs(&[user_apps.clone(), sys_apps.clone()]);
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded[0].exec, "user-editor", "o app do usuário deve ter precedência");

        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn index_nao_panic_em_dirs_ausentes() {
        let _ = index_applications();
    }
}
