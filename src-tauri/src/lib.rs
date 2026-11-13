mod desktop;
mod executor;
mod user_commands;

use std::collections::HashMap;
use std::sync::{RwLock, RwLockReadGuard, RwLockWriteGuard};

use tauri::{AppHandle, Manager, WindowEvent};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};

/// Item exibido na palette.
#[derive(Debug, Clone, serde::Serialize, PartialEq, Eq)]
pub struct Item {
    pub id: String,
    pub name: String,
    pub description: String,
    pub kind: String,
}

/// Catálogo atômico contendo itens e ações correspondentes.
#[derive(Debug, Default, Clone)]
pub struct Catalog {
    pub items: Vec<Item>,
    pub actions: HashMap<String, executor::Action>,
}

/// Estado global: catálogo protegido por RwLock com recuperação de envenenamento (poison recovery).
pub struct AppState {
    pub catalog: RwLock<Catalog>,
}

impl AppState {
    pub fn new(items: Vec<Item>, actions: HashMap<String, executor::Action>) -> Self {
        Self {
            catalog: RwLock::new(Catalog { items, actions }),
        }
    }

    pub fn read_catalog(&self) -> RwLockReadGuard<'_, Catalog> {
        self.catalog
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub fn write_catalog(&self) -> RwLockWriteGuard<'_, Catalog> {
        self.catalog
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

#[tauri::command]
fn get_items(state: tauri::State<AppState>) -> Vec<Item> {
    state.read_catalog().items.clone()
}

#[tauri::command]
fn reload_items(app: AppHandle, state: tauri::State<AppState>) -> Vec<Item> {
    let (items, actions) = executor::collect_items();
    {
        let mut catalog = state.write_catalog();
        catalog.items = items.clone();
        catalog.actions = actions;
    }
    let _ = app; // reservado para notificações futuras
    items
}

#[tauri::command]
fn hide_window(app: AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.hide();
    }
}

/// Executa a ação do item. Retorna feedback opcional (ex.: "Copiado!").
/// O guard de leitura do RwLock é liberado estritamente antes da execução
/// ou da ocultação da janela, evitando contenção de concorrência.
#[tauri::command]
fn execute_item(
    app: AppHandle,
    state: tauri::State<AppState>,
    id: String,
) -> Result<String, String> {
    let action = {
        let catalog = state.read_catalog();
        catalog
            .actions
            .get(&id)
            .cloned()
            .ok_or_else(|| format!("item não encontrado: {id}"))?
    };

    let feedback = executor::execute(action)?;
    if feedback.is_empty() {
        if let Some(w) = app.get_webview_window("main") {
            let _ = w.hide();
        }
    }
    Ok(feedback)
}

fn toggle_window(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        if w.is_visible().unwrap_or(false) {
            let _ = w.hide();
        } else {
            let _ = w.center();
            let _ = w.show();
            let _ = w.set_focus();
        }
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, _shortcut, event| {
                    if event.state == ShortcutState::Pressed {
                        toggle_window(app);
                    }
                })
                .build(),
        )
        .setup(|app| {
            // Hotkey configurável em ~/.config/launcher/config.yaml
            let hotkey = executor::load_hotkey();
            let shortcut: Shortcut = hotkey
                .parse()
                .or_else(|_| "super+space".parse())
                .map_err(|e| format!("hotkey inválida “{hotkey}”: {e:?}"))?;
            app.global_shortcut().register(shortcut)?;

            // Índice inicial de apps + comandos
            let (items, actions) = executor::collect_items();
            app.manage(AppState::new(items, actions));
            Ok(())
        })
        .on_window_event(|window, event| {
            // Esconde ao perder foco (comportamento Raycast/Ulauncher)
            if let WindowEvent::Focused(false) = event {
                if window.label() == "main" {
                    let _ = window.hide();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            get_items,
            reload_items,
            execute_item,
            hide_window
        ])
        .run(tauri::generate_context!())
        .expect("erro ao rodar o launcher");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_rwlock_poison_recovery() {
        let state = AppState::new(
            vec![Item {
                id: "test:1".into(),
                name: "Teste 1".into(),
                description: "Desc".into(),
                kind: "app".into(),
            }],
            HashMap::new(),
        );

        // Provoca pânico intencional enquanto mantém o write lock em outra thread
        let _ = std::thread::spawn({
            let catalog_ptr = std::sync::Arc::new(&state.catalog);
            // Referência direta à referência estática ou segura
            move || {
                let _ = catalog_ptr;
            }
        });

        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let mut guard = state.catalog.write().unwrap();
            guard.items.push(Item {
                id: "test:panic".into(),
                name: "Panic Item".into(),
                description: "".into(),
                kind: "app".into(),
            });
            panic!("pânico proposital para envenenar o RwLock");
        }));

        assert!(state.catalog.is_poisoned(), "lock deve ficar envenenado após pânico");

        // Leitura resiliente a envenenamento
        let catalog_read = state.read_catalog();
        assert_eq!(catalog_read.items.len(), 2);
        drop(catalog_read);

        // Escrita resiliente a envenenamento
        let mut catalog_write = state.write_catalog();
        catalog_write.items.push(Item {
            id: "test:recovered".into(),
            name: "Recovered".into(),
            description: "".into(),
            kind: "app".into(),
        });
        drop(catalog_write);

        let catalog_after = state.read_catalog();
        assert_eq!(catalog_after.items.len(), 3);
        assert_eq!(catalog_after.items[2].id, "test:recovered");
    }
}
