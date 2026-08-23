mod desktop;
mod executor;
mod user_commands;

use std::collections::HashMap;
use std::sync::Mutex;

use tauri::{AppHandle, Manager, WindowEvent};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};

/// Item exibido na palette.
#[derive(Debug, Clone, serde::Serialize)]
pub struct Item {
    pub id: String,
    pub name: String,
    pub description: String,
    pub kind: String,
}

/// Estado global: itens visíveis + ações executáveis por id.
pub struct AppState {
    items: Mutex<Vec<Item>>,
    actions: Mutex<HashMap<String, executor::Action>>,
}

#[tauri::command]
fn get_items(state: tauri::State<AppState>) -> Vec<Item> {
    state.items.lock().unwrap().clone()
}

#[tauri::command]
fn reload_items(app: AppHandle, state: tauri::State<AppState>) -> Vec<Item> {
    let (items, actions) = executor::collect_items();
    *state.items.lock().unwrap() = items.clone();
    *state.actions.lock().unwrap() = actions;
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
#[tauri::command]
fn execute_item(
    app: AppHandle,
    state: tauri::State<AppState>,
    id: String,
) -> Result<String, String> {
    let action = state
        .actions
        .lock()
        .unwrap()
        .get(&id)
        .cloned()
        .ok_or_else(|| format!("item não encontrado: {id}"))?;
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
            app.manage(AppState {
                items: Mutex::new(items),
                actions: Mutex::new(actions),
            });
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
