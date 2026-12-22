use tauri::{AppHandle, Manager, Webview};

fn checked_webview(app: &AppHandle, label: &str) -> Result<Webview, String> {
    if !label.starts_with("tab-") || label.len() > 48 {
        return Err("Onglet invalide.".into());
    }
    app.get_webview(label).ok_or_else(|| "Onglet introuvable.".into())
}

fn normalize_address(input: &str) -> Result<url::Url, String> {
    let value = input.trim();
    if value.is_empty() {
        return Err("Saisis une adresse ou une recherche.".into());
    }

    let candidate = if value.contains(' ') || (!value.contains("://") && !value.contains('.') && !value.starts_with("localhost")) {
        format!("https://duckduckgo.com/?q={}", url::form_urlencoded::byte_serialize(value.as_bytes()).collect::<String>())
    } else if value.starts_with("http://") || value.starts_with("https://") {
        value.to_string()
    } else {
        format!("https://{value}")
    };

    let parsed = url::Url::parse(&candidate).map_err(|_| "Adresse invalide.".to_string())?;
    match parsed.scheme() {
        "http" | "https" => Ok(parsed),
        _ => Err("Seules les adresses HTTP et HTTPS sont autorisées.".into()),
    }
}

#[tauri::command]
fn navigate_tab(app: AppHandle, label: String, address: String) -> Result<String, String> {
    let target = normalize_address(&address)?;
    let view = checked_webview(&app, &label)?;
    view.navigate(target.clone()).map_err(|e| e.to_string())?;
    Ok(target.to_string())
}

#[tauri::command]
fn tab_back(app: AppHandle, label: String) -> Result<(), String> {
    checked_webview(&app, &label)?
        .eval("history.back();")
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn tab_forward(app: AppHandle, label: String) -> Result<(), String> {
    checked_webview(&app, &label)?
        .eval("history.forward();")
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn tab_reload(app: AppHandle, label: String) -> Result<(), String> {
    checked_webview(&app, &label)?
        .eval("location.reload();")
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn tab_current_url(app: AppHandle, label: String) -> Result<String, String> {
    checked_webview(&app, &label)?
        .url()
        .map(|url| url.to_string())
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn tab_focus(app: AppHandle, label: String) -> Result<(), String> {
    checked_webview(&app, &label)?
        .set_focus()
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn tab_close(app: AppHandle, label: String) -> Result<(), String> {
    checked_webview(&app, &label)?
        .close()
        .map_err(|e| e.to_string())
}

pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            navigate_tab,
            tab_back,
            tab_forward,
            tab_reload,
            tab_current_url,
            tab_focus,
            tab_close
        ])
        .run(tauri::generate_context!())
        .expect("Erreur au démarrage de MRS Browser");
}