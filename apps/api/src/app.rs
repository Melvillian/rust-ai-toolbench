//! Route definitions for the API server.
//!
//! [`create_app`] is runtime-agnostic: it returns a plain [`Router`] that
//! `main.rs` serves over a TCP listener and that the tests drive directly with
//! `tower::ServiceExt::oneshot` (no socket, no spawned server).
//!
//! In production the web app (a Render static site on its own onrender.com
//! origin) calls this service cross-origin, so [`create_app`] takes the browser
//! origins to allow via CORS (`ALLOWED_ORIGIN`, see [`parse_allowed_origins`]).

use axum::Router;
use axum::extract::DefaultBodyLimit;
use axum::http::{HeaderValue, Method, StatusCode, header};
use axum::response::{IntoResponse, Json, Response};
use axum::routing::{any, get};
use serde::Serialize;
use tower_http::cors::{AllowOrigin, CorsLayer};
use tower_http::trace::TraceLayer;

/// Maximum accepted request body size: 10 MiB — parity with the pre-migration
/// middleware's limit. Enforced by [`DefaultBodyLimit`] whenever a handler
/// actually reads the body (extractors such as `Bytes`, `String`, `Json`).
/// None of the current handlers read a body, so the layer is a guard rail for
/// future routes rather than something the tests can observe today.
pub const MAX_BODY_BYTES: usize = 10 * 1024 * 1024;

#[derive(Debug, Serialize)]
struct Health {
    status: &'static str,
    /// RFC 3339 UTC timestamp, e.g. `2026-08-31T12:34:56.789Z`.
    timestamp: String,
}

#[derive(Debug, Serialize)]
struct Hello {
    message: &'static str,
}

#[derive(Debug, Serialize)]
struct Info {
    service: &'static str,
    version: &'static str,
    endpoints: &'static [&'static str],
}

#[derive(Debug, Serialize)]
struct ApiError {
    error: &'static str,
}

/// Parse `ALLOWED_ORIGIN`: a comma-separated list of browser origins such as
/// `https://myrepo-web.onrender.com`. A trailing `/` is dropped, since a
/// browser's `Origin` header never has one. Unset or empty → no origins, which
/// means same-origin only (local dev reaches the api through the `dx serve`
/// proxy, so it needs none).
pub fn parse_allowed_origins(raw: Option<&str>) -> anyhow::Result<Vec<HeaderValue>> {
    raw.unwrap_or_default()
        .split(',')
        .map(|origin| origin.trim().trim_end_matches('/'))
        .filter(|origin| !origin.is_empty())
        .map(|origin| {
            HeaderValue::from_str(origin)
                .map_err(|e| anyhow::anyhow!("invalid ALLOWED_ORIGIN entry {origin:?}: {e}"))
        })
        .collect()
}

/// Build the application router. `allowed_origins` are the browser origins
/// allowed to call it cross-origin (no wildcard); empty disables CORS.
pub fn create_app(allowed_origins: Vec<HeaderValue>) -> Router {
    let router = Router::new()
        .route("/health", get(health))
        .route("/api/hello", get(hello))
        .route("/api/info", get(info))
        // Unknown /api paths are JSON 404s. `/api/{*rest}` does not match bare
        // `/api`, so register both. The web app (apps/web) is NOT served here —
        // it deploys as a Render static site that calls this service
        // cross-origin (see the render-deploys skill).
        .route("/api", any(api_not_found))
        .route("/api/{*rest}", any(api_not_found))
        // Hono's `app.all('/api/*')` also swallowed wrong-method requests to the
        // known routes (e.g. `POST /api/hello`) with the JSON 404. axum would
        // answer 405 by default; this fallback restores the JSON 404 for parity.
        .method_not_allowed_fallback(api_not_found)
        // Everything else (`/`, `/about`, ...) gets axum's default empty 404.
        .layer(DefaultBodyLimit::max(MAX_BODY_BYTES));

    // Added after the routes so it wraps them: preflight `OPTIONS` requests are
    // answered here, before `method_not_allowed_fallback` could 404 them.
    let router = if allowed_origins.is_empty() {
        router
    } else {
        router.layer(
            CorsLayer::new()
                .allow_origin(AllowOrigin::list(allowed_origins))
                .allow_methods([
                    Method::GET,
                    Method::POST,
                    Method::PUT,
                    Method::PATCH,
                    Method::DELETE,
                ])
                .allow_headers([header::CONTENT_TYPE, header::AUTHORIZATION]),
        )
    };
    router.layer(TraceLayer::new_for_http())
}

async fn health() -> Json<Health> {
    Json(Health {
        status: "ok",
        timestamp: chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true),
    })
}

async fn hello() -> Json<Hello> {
    Json(Hello {
        message: "Hello from the api endpoint!",
    })
}

async fn info() -> Json<Info> {
    Json(Info {
        service: "api",
        version: env!("CARGO_PKG_VERSION"),
        endpoints: &["/health", "/api/hello", "/api/info"],
    })
}

async fn api_not_found() -> Response {
    (StatusCode::NOT_FOUND, Json(ApiError { error: "not found" })).into_response()
}

#[cfg(test)]
mod tests {
    use axum::body::Body;
    use axum::http::{HeaderValue, Method, Request, StatusCode, header};
    use http_body_util::BodyExt;
    use serde_json::{Value, json};
    use tower::ServiceExt;

    use super::{create_app, parse_allowed_origins};
    use hegel::TestCase;
    use hegel::generators as gs;

    const WEB_ORIGIN: &str = "https://repo-web.onrender.com";

    async fn send(method: Method, path: &str) -> (StatusCode, Option<String>, Vec<u8>) {
        let req = Request::builder()
            .method(method)
            .uri(path)
            .body(Body::empty())
            .expect("valid request");
        let res = create_app(Vec::new())
            .oneshot(req)
            .await
            .expect("infallible service");
        let status = res.status();
        let content_type = res
            .headers()
            .get(header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .map(str::to_owned);
        let body = res.into_body().collect().await.expect("body").to_bytes();
        (status, content_type, body.to_vec())
    }

    async fn get_json(path: &str) -> (StatusCode, Value) {
        let (status, content_type, body) = send(Method::GET, path).await;
        assert_eq!(
            content_type.as_deref(),
            Some("application/json"),
            "{path} should respond with JSON"
        );
        let value = serde_json::from_slice(&body).expect("JSON body");
        (status, value)
    }

    #[tokio::test]
    async fn health_returns_ok_with_a_valid_timestamp() {
        let (status, body) = get_json("/health").await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body["status"], "ok");
        let ts = body["timestamp"].as_str().expect("timestamp is a string");
        chrono::DateTime::parse_from_rfc3339(ts).expect("timestamp is RFC 3339");
    }

    #[tokio::test]
    async fn hello_returns_the_greeting() {
        let (status, body) = get_json("/api/hello").await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body, json!({ "message": "Hello from the api endpoint!" }));
    }

    #[tokio::test]
    async fn info_returns_service_metadata() {
        let (status, body) = get_json("/api/info").await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(
            body,
            json!({
                "service": "api",
                "version": env!("CARGO_PKG_VERSION"),
                "endpoints": ["/health", "/api/hello", "/api/info"],
            })
        );
    }

    #[tokio::test]
    async fn unknown_api_paths_return_a_json_404() {
        for path in ["/api", "/api/nope", "/api/nested/deeper"] {
            let (status, body) = get_json(path).await;
            assert_eq!(status, StatusCode::NOT_FOUND, "{path}");
            assert_eq!(body, json!({ "error": "not found" }), "{path}");
        }
    }

    #[tokio::test]
    async fn wrong_method_on_known_api_route_returns_a_json_404() {
        // Hono's `app.all('/api/*')` catch-all answered these with the JSON 404;
        // `method_not_allowed_fallback` keeps that behaviour instead of a 405.
        for (method, path) in [
            (Method::POST, "/api/hello"),
            (Method::DELETE, "/api/info"),
            (Method::PUT, "/api/nope"),
        ] {
            let (status, content_type, body) = send(method.clone(), path).await;
            assert_eq!(status, StatusCode::NOT_FOUND, "{method} {path}");
            assert_eq!(content_type.as_deref(), Some("application/json"));
            let body: Value = serde_json::from_slice(&body).expect("JSON body");
            assert_eq!(body, json!({ "error": "not found" }), "{method} {path}");
        }
    }

    #[tokio::test]
    async fn static_api_routes_win_over_the_wildcard_404() {
        // `/api/hello` and `/api/info` must not be shadowed by `/api/{*rest}`.
        let (status, body) = get_json("/api/hello").await;
        assert_eq!(status, StatusCode::OK);
        assert_ne!(body, json!({ "error": "not found" }));
        let (status, _) = get_json("/api/info").await;
        assert_eq!(status, StatusCode::OK);
    }

    #[tokio::test]
    async fn non_api_paths_404_because_the_web_app_is_a_static_site() {
        for path in ["/", "/about"] {
            let (status, _, body) = send(Method::GET, path).await;
            assert_eq!(status, StatusCode::NOT_FOUND, "{path}");
            assert!(body.is_empty(), "{path} should be axum's plain 404");
        }
    }

    /// Send `req` to an app that allows [`WEB_ORIGIN`]; return the status and
    /// the `Access-Control-Allow-Origin` header.
    async fn send_cors(req: Request<Body>) -> (StatusCode, Option<String>) {
        let origins = parse_allowed_origins(Some(WEB_ORIGIN)).unwrap();
        let res = create_app(origins)
            .oneshot(req)
            .await
            .expect("infallible service");
        let allow = res
            .headers()
            .get(header::ACCESS_CONTROL_ALLOW_ORIGIN)
            .and_then(|v| v.to_str().ok())
            .map(str::to_owned);
        (res.status(), allow)
    }

    fn request(method: Method, origin: &str) -> axum::http::request::Builder {
        Request::builder()
            .method(method)
            .uri("/api/hello")
            .header(header::ORIGIN, origin)
    }

    #[test]
    fn allowed_origins_parse_lists_and_drop_trailing_slashes() {
        let parsed =
            parse_allowed_origins(Some(" https://a.example/ , https://b.example,")).unwrap();
        assert_eq!(parsed, ["https://a.example", "https://b.example"]);
        assert_eq!(
            parse_allowed_origins(None).unwrap(),
            Vec::<HeaderValue>::new()
        );
        assert_eq!(
            parse_allowed_origins(Some("  ")).unwrap(),
            Vec::<HeaderValue>::new()
        );
    }

    #[tokio::test]
    async fn cors_allows_the_configured_origin() {
        let req = request(Method::GET, WEB_ORIGIN)
            .body(Body::empty())
            .unwrap();
        let (status, allow) = send_cors(req).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(allow.as_deref(), Some(WEB_ORIGIN));
    }

    #[tokio::test]
    async fn cors_answers_preflight_for_the_configured_origin() {
        let req = request(Method::OPTIONS, WEB_ORIGIN)
            .header(header::ACCESS_CONTROL_REQUEST_METHOD, "GET")
            .body(Body::empty())
            .unwrap();
        let (status, allow) = send_cors(req).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(allow.as_deref(), Some(WEB_ORIGIN));
    }

    #[tokio::test]
    async fn cors_does_not_allow_other_origins() {
        let req = request(Method::GET, "https://evil.example")
            .body(Body::empty())
            .unwrap();
        let (_, allow) = send_cors(req).await;
        assert_eq!(allow, None);
    }

    #[tokio::test]
    async fn no_cors_headers_without_allowed_origins() {
        let req = request(Method::GET, WEB_ORIGIN)
            .body(Body::empty())
            .unwrap();
        let res = create_app(Vec::new()).oneshot(req).await.unwrap();
        assert!(
            !res.headers()
                .contains_key(header::ACCESS_CONTROL_ALLOW_ORIGIN)
        );
    }

    #[test]
    fn only_separators_and_blanks_is_no_origins() {
        assert_eq!(
            parse_allowed_origins(Some(" , ,")).unwrap(),
            Vec::<HeaderValue>::new()
        );
    }

    #[hegel::test]
    fn prop_parse_allowed_origins_never_panics(tc: TestCase) {
        let raw = tc.draw(gs::optional(gs::text()));
        let _ = parse_allowed_origins(raw.as_deref());
    }

    #[hegel::test]
    fn prop_parse_allowed_origins_returns_the_origins_in_order(tc: TestCase) {
        let origin =
            gs::from_regex("https?://[a-z0-9]([a-z0-9.-]{0,20}[a-z0-9])?(:[1-9][0-9]{0,3})?")
                .fullmatch(true);
        let origins = tc.draw(gs::vecs(origin).max_size(5));
        let padding = || gs::sampled_from(&["", " ", "\t"]);
        let mut raw = String::new();
        for (i, origin) in origins.iter().enumerate() {
            if i > 0 {
                raw.push_str(tc.draw(gs::sampled_from(&[",", ",,", ", ,"])));
            }
            raw.push_str(tc.draw(padding()));
            raw.push_str(origin);
            raw.push_str(&"/".repeat(tc.draw(gs::integers::<usize>().max_value(2))));
            raw.push_str(tc.draw(padding()));
        }
        let expected: Vec<HeaderValue> = origins
            .iter()
            .map(|origin| HeaderValue::from_str(origin).unwrap())
            .collect();
        assert_eq!(
            parse_allowed_origins(Some(&raw)).unwrap(),
            expected,
            "{raw:?}"
        );
    }
}
