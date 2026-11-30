use tauri::AppHandle;

#[tauri::command]
pub fn get_version(app: AppHandle) -> String {
    app.package_info().version.to_string()
}

#[tauri::command(rename_all = "camelCase")]
pub fn open_external_link(url: String) -> Result<(), String> {
    let (scheme, _) = url
        .split_once(':')
        .ok_or_else(|| "La URL no contiene un esquema válido".to_owned())?;
    if !matches!(
        scheme.to_ascii_lowercase().as_str(),
        "http" | "https" | "mailto"
    ) {
        return Err("Solo se permiten enlaces http, https o mailto".into());
    }
    open::that_detached(url).map_err(|error| error.to_string())
}
