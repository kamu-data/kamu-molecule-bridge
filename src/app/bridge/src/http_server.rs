use std::net::SocketAddr;
use std::sync::Arc;

pub type HttpServeFuture = axum::serve::Serve<
    tokio::net::TcpListener,
    axum::routing::IntoMakeService<axum::Router>,
    axum::Router,
>;

#[async_trait::async_trait]
pub trait StateRequester: Send + Sync {
    async fn request_as_json(&self) -> serde_json::Value;
}

pub async fn build(
    address: std::net::IpAddr,
    http_port: u16,
    metrics_reg: prometheus::Registry,
    state_requester: Arc<dyn StateRequester>,
) -> eyre::Result<(HttpServeFuture, SocketAddr)> {
    let app = axum::Router::new()
        .route("/", axum::routing::get(version_handler))
        .route("/system/health", axum::routing::get(health_handler))
        .route(
            "/system/metrics",
            axum::routing::get(observability::metrics::metrics_handler_raw),
        )
        .route(
            "/system/state",
            axum::routing::get(axum::routing::get(state_handler)),
        )
        .fallback(observability::axum::unknown_fallback_handler)
        .layer(axum::extract::Extension(metrics_reg))
        .layer(axum::extract::Extension(state_requester));

    let addr = SocketAddr::from((address, http_port));
    let listener = tokio::net::TcpListener::bind(addr).await?;
    let local_addr = listener.local_addr()?;

    let server = axum::serve(listener, app.into_make_service());
    Ok((server, local_addr))
}

#[derive(Debug, serde::Serialize)]
pub struct VersionInfo {
    pub name: &'static str,
    pub version: &'static str,
    pub git: GitInfo,
    pub build: BuildInfo,
}

#[derive(Debug, serde::Serialize)]
pub struct GitInfo {
    pub sha: &'static str,
    pub describe: &'static str,
    pub branch: &'static str,
    pub commit_timestamp: &'static str,
    pub dirty: bool,
}

#[derive(Debug, serde::Serialize)]
pub struct BuildInfo {
    pub timestamp: &'static str,
    pub target_triple: &'static str,
    pub debug: bool,
    pub opt_level: &'static str,
    pub rustc_semver: &'static str,
    pub rustc_channel: &'static str,
}

/// Version information captured at compile time (see `build.rs`)
pub static VERSION_INFO: VersionInfo = VersionInfo {
    name: env!("CARGO_PKG_NAME"),
    version: env!("CARGO_PKG_VERSION"),
    git: GitInfo {
        sha: env!("VERGEN_GIT_SHA"),
        describe: env!("VERGEN_GIT_DESCRIBE"),
        branch: env!("VERGEN_GIT_BRANCH"),
        commit_timestamp: env!("VERGEN_GIT_COMMIT_TIMESTAMP"),
        dirty: const_str_eq(env!("VERGEN_GIT_DIRTY"), "true"),
    },
    build: BuildInfo {
        timestamp: env!("VERGEN_BUILD_TIMESTAMP"),
        target_triple: env!("VERGEN_CARGO_TARGET_TRIPLE"),
        debug: const_str_eq(env!("VERGEN_CARGO_DEBUG"), "true"),
        opt_level: env!("VERGEN_CARGO_OPT_LEVEL"),
        rustc_semver: env!("VERGEN_RUSTC_SEMVER"),
        rustc_channel: env!("VERGEN_RUSTC_CHANNEL"),
    },
};

const fn const_str_eq(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    if a.len() != b.len() {
        return false;
    }
    let mut i = 0;
    while i < a.len() {
        if a[i] != b[i] {
            return false;
        }
        i += 1;
    }
    true
}

pub async fn version_handler() -> axum::Json<&'static VersionInfo> {
    axum::Json(&VERSION_INFO)
}

pub async fn health_handler(
    axum::extract::Query(_args): axum::extract::Query<observability::health::CheckArgs>,
) -> Result<axum::Json<observability::health::CheckSuccess>, observability::health::CheckError> {
    Ok(axum::Json(observability::health::CheckSuccess { ok: true }))
}

pub async fn state_handler(
    axum::extract::Extension(state_requester): axum::extract::Extension<Arc<dyn StateRequester>>,
) -> axum::Json<serde_json::Value> {
    let state_json = state_requester.request_as_json().await;
    axum::Json(state_json)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_version_handler() {
        let axum::Json(info) = version_handler().await;
        let json = serde_json::to_value(info).unwrap();

        assert_eq!(json["name"], env!("CARGO_PKG_NAME"));
        assert_eq!(json["version"], env!("CARGO_PKG_VERSION"));
        assert_eq!(json["git"]["sha"].as_str().unwrap().len(), 40);
        assert!(json["git"]["dirty"].is_boolean());
        assert!(json["build"]["debug"].is_boolean());
    }
}
