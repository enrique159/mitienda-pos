use serde_json::Value;

const LEGACY_ENV: &str = include_str!("../../packages/env.json");

pub(crate) fn api_url() -> String {
    std::env::var("MITIENDA_API_URL")
        .ok()
        .filter(|value| !value.trim().is_empty())
        .or_else(|| {
            serde_json::from_str::<Value>(LEGACY_ENV)
                .ok()?
                .get("API_URL")?
                .as_str()
                .map(str::to_owned)
        })
        .unwrap_or_else(|| "http://localhost:3333".into())
        .trim_end_matches('/')
        .to_owned()
}

pub(crate) async fn get(path: &str, token: Option<&str>) -> Result<Value, String> {
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(10))
        .build()
        .map_err(|error| error.to_string())?;
    let mut request = client.get(format!("{}/{}", api_url(), path.trim_start_matches('/')));
    if let Some(token) = token {
        request = request.bearer_auth(token);
    }
    request
        .send()
        .await
        .map_err(remote_error)?
        .error_for_status()
        .map_err(remote_error)?
        .json::<Value>()
        .await
        .map_err(|error| error.to_string())
}

pub(crate) async fn post(
    path: &str,
    payload: &Value,
    token: Option<&str>,
) -> Result<Value, String> {
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(10))
        .build()
        .map_err(|error| error.to_string())?;
    let mut request = client
        .post(format!("{}/{}", api_url(), path.trim_start_matches('/')))
        .json(payload);
    if let Some(token) = token {
        request = request.bearer_auth(token);
    }
    request
        .send()
        .await
        .map_err(remote_error)?
        .error_for_status()
        .map_err(remote_error)?
        .json::<Value>()
        .await
        .map_err(|error| error.to_string())
}

fn remote_error(error: reqwest::Error) -> String {
    if error.is_timeout() {
        "El tiempo de respuesta se ha excedido, intenta de nuevo.".into()
    } else if error.is_connect() {
        "Parece que el servidor no está disponible, intenta más tarde.".into()
    } else if let Some(status) = error.status() {
        format!("Error HTTP {}: {}", status.as_u16(), error)
    } else {
        error.to_string()
    }
}
