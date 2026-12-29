#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use serde_json::Value;
#[tauri::command]
async fn operate(name: String, args: Value) -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(move || {
        novel_studio::call(&name, &args, true).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}
#[tauri::command]
fn show_files(novel_id: String) -> Result<(), String> {
    let mut dir = novel_studio::home();
    if !novel_id.is_empty() {
        if novel_id.len() != 32 || !novel_id.bytes().all(|x| x.is_ascii_hexdigit()) {
            return Err("无效作品".into());
        }
        dir.push(novel_id)
    }
    if !dir.is_dir() || dir.is_symlink() {
        return Err("无法打开作品目录".into());
    }
    #[cfg(target_os = "macos")]
    let opener = "/usr/bin/open";
    #[cfg(windows)]
    let opener = "explorer.exe";
    #[cfg(not(any(windows, target_os = "macos")))]
    let opener = "xdg-open";
    std::process::Command::new(opener)
        .arg(dir)
        .spawn()
        .map_err(|e| e.to_string())?;
    Ok(())
}
#[tauri::command]
fn appearance(app: tauri::AppHandle, mode: String) -> Result<(), String> {
    app.set_theme(match mode.as_str() {
        "dark" => Some(tauri::Theme::Dark),
        "light" => Some(tauri::Theme::Light),
        _ => None,
    });
    Ok(())
}
fn main() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![operate, show_files, appearance])
        .run(tauri::generate_context!())
        .expect("Novel Studio");
}
