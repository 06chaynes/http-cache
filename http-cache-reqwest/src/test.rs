use crate::{error, Cache};
use std::sync::Arc;

use http_cache::*;
use reqwest::Client;
use reqwest_middleware::ClientBuilder;
use url::Url;
use wiremock::{
    matchers::{header, method},
    Mock, MockServer, ResponseTemplate,
};

pub(crate) fn build_mock(
    cache_control_val: &str,
    body: &[u8],
    status: u16,
    expect: u64,
) -> Mock {
    Mock::given(method(GET))
        .respond_with(
            ResponseTemplate::new(status)
                .insert_header("cache-control", cache_control_val)
                .set_body_bytes(body),
        )
        .expect(expect)
}

const GET: &str = "GET";

const TEST_BODY: &[u8] = b"test";

const CACHEABLE_PUBLIC: &str = "max-age=86400, public";

#[test]
#[allow(clippy::default_constructed_unit_structs)]
fn test_errors() -> Result<()> {
    // Testing the Debug, Default, and Clone traits for the error types
    let br = error::BadRequest::default();
    assert_eq!(format!("{:?}", br.clone()), "BadRequest",);
    assert_eq!(
        br.to_string(),
        "Request object is not cloneable. Are you passing a streaming body?"
            .to_string(),
    );
    Ok(())
}

#[tokio::test]
async fn default_mode() -> Result<()> {
    let mock_server = MockServer::start().await;
    let m = build_mock(CACHEABLE_PUBLIC, TEST_BODY, 200, 1);
    let _mock_guard = mock_server.register_as_scoped(m).await;
    let url = format!("{}/", &mock_server.uri());
    let manager = MokaManager::default();

    // Construct reqwest client with cache defaults
    let client = ClientBuilder::new(Client::new())
        .with(Cache(HttpCache {
            mode: CacheMode::Default,
            manager: manager.clone(),
            options: HttpCacheOptions::default(),
        }))
        .build();

    // Cold pass to load cache
    client.get(url.clone()).send().await?;

    // Try to load cached object
    let data = manager.get(&format!("{}:{}", GET, &Url::parse(&url)?)).await?;
    assert!(data.is_some());

    // Hot pass to make sure the expect response was returned
    let res = client.get(url).send().await?;
    assert_eq!(res.bytes().await?, TEST_BODY);
    Ok(())
}

#[tokio::test]
async fn default_mode_with_options() -> Result<()> {
    let mock_server = MockServer::start().await;
    let m = build_mock(CACHEABLE_PUBLIC, TEST_BODY, 200, 1);
    let _mock_guard = mock_server.register_as_scoped(m).await;
    let url = format!("{}/", &mock_server.uri());
    let manager = MokaManager::default();

    // Construct reqwest client with cache options override
    let client = ClientBuilder::new(Client::new())
        .with(Cache(HttpCache {
            mode: CacheMode::Default,
            manager: manager.clone(),
            options: HttpCacheOptions {
                cache_key: None,
                cache_options: Some(CacheOptions {
                    shared: false,
                    ..Default::default()
                }),
                cache_mode_fn: None,
                cache_bust: None,
                cache_status_headers: true,
            },
        }))
        .build();

    // Cold pass to load cache
    client.get(url.clone()).send().await?;

    // Try to load cached object
    let data = manager.get(&format!("{}:{}", GET, &Url::parse(&url)?)).await?;
    assert!(data.is_some());
    Ok(())
}

#[tokio::test]
async fn no_cache_mode() -> Result<()> {
    let mock_server = MockServer::start().await;
    let m = build_mock(CACHEABLE_PUBLIC, TEST_BODY, 200, 2);
    let _mock_guard = mock_server.register_as_scoped(m).await;
    let url = format!("{}/", &mock_server.uri());
    let manager = MokaManager::default();

    // Construct reqwest client with cache defaults
    let client = ClientBuilder::new(Client::new())
        .with(Cache(HttpCache {
            mode: CacheMode::NoCache,
            manager: manager.clone(),
            options: HttpCacheOptions::default(),
        }))
        .build();

    // Remote request and should cache
    client.get(url.clone()).send().await?;

    // Try to load cached object
    let data = manager.get(&format!("{}:{}", GET, &Url::parse(&url)?)).await?;
    assert!(data.is_some());

    // To verify our endpoint receives the request rather than a cache hit
    client.get(url).send().await?;
    Ok(())
}

#[tokio::test]
async fn reload_mode() -> Result<()> {
    let mock_server = MockServer::start().await;
    let m = build_mock(CACHEABLE_PUBLIC, TEST_BODY, 200, 2);
    let _mock_guard = mock_server.register_as_scoped(m).await;
    let url = format!("{}/", &mock_server.uri());
    let manager = MokaManager::default();

    // Construct reqwest client with cache options override
    let client = ClientBuilder::new(Client::new())
        .with(Cache(HttpCache {
            mode: CacheMode::Reload,
            manager: manager.clone(),
            options: HttpCacheOptions {
                cache_key: None,
                cache_options: Some(CacheOptions {
                    shared: false,
                    ..Default::default()
                }),
                cache_mode_fn: None,
                cache_bust: None,
                cache_status_headers: true,
            },
        }))
        .build();

    // Cold pass to load cache
    client.get(url.clone()).send().await?;

    // Try to load cached object
    let data = manager.get(&format!("{}:{}", GET, &Url::parse(&url)?)).await?;
    assert!(data.is_some());

    // Another pass to make sure request is made to the endpoint
    client.get(url).send().await?;

    Ok(())
}

#[tokio::test]
async fn custom_cache_key() -> Result<()> {
    let mock_server = MockServer::start().await;
    let m = build_mock(CACHEABLE_PUBLIC, TEST_BODY, 200, 1);
    let _mock_guard = mock_server.register_as_scoped(m).await;
    let url = format!("{}/", &mock_server.uri());
    let manager = MokaManager::default();

    // Construct reqwest client with cache defaults and custom cache key
    let client = ClientBuilder::new(Client::new())
        .with(Cache(HttpCache {
            mode: CacheMode::Default,
            manager: manager.clone(),
            options: HttpCacheOptions {
                cache_key: Some(Arc::new(|req: &http::request::Parts| {
                    format!("{}:{}:{:?}:test", req.method, req.uri, req.version)
                })),
                cache_options: None,
                cache_mode_fn: None,
                cache_bust: None,
                cache_status_headers: true,
            },
        }))
        .build();

    // Remote request and should cache
    client.get(url.clone()).send().await?;

    // Try to load cached object
    let data = manager
        .get(&format!("{}:{}:{:?}:test", GET, &url, http::Version::HTTP_11))
        .await?;

    assert!(data.is_some());
    Ok(())
}

#[tokio::test]
async fn custom_cache_mode_fn() -> Result<()> {
    let mock_server = MockServer::start().await;
    let m = build_mock(CACHEABLE_PUBLIC, TEST_BODY, 200, 2);
    let _mock_guard = mock_server.register_as_scoped(m).await;
    let url = format!("{}/test.css", &mock_server.uri());
    let manager = MokaManager::default();

    // Construct reqwest client with cache defaults and custom cache mode
    let client = ClientBuilder::new(Client::new())
        .with(Cache(HttpCache {
            mode: CacheMode::NoStore,
            manager: manager.clone(),
            options: HttpCacheOptions {
                cache_key: None,
                cache_options: None,
                cache_mode_fn: Some(Arc::new(|req: &http::request::Parts| {
                    if req.uri.path().ends_with(".css") {
                        CacheMode::Default
                    } else {
                        CacheMode::NoStore
                    }
                })),
                cache_bust: None,
                cache_status_headers: true,
            },
        }))
        .build();

    // Remote request and should cache
    client.get(url.clone()).send().await?;

    // Try to load cached object
    let data = manager.get(&format!("{}:{}", GET, &Url::parse(&url)?)).await?;
    assert!(data.is_some());

    let url = format!("{}/", &mock_server.uri());
    // To verify our endpoint receives the request rather than a cache hit
    client.get(url.clone()).send().await?;

    // Check no cache object was created
    let data = manager.get(&format!("{}:{}", GET, &Url::parse(&url)?)).await?;
    assert!(data.is_none());

    Ok(())
}

#[tokio::test]
async fn override_cache_mode() -> Result<()> {
    let mock_server = MockServer::start().await;
    let m = build_mock(CACHEABLE_PUBLIC, TEST_BODY, 200, 2);
    let _mock_guard = mock_server.register_as_scoped(m).await;
    let url = format!("{}/test.css", &mock_server.uri());
    let manager = MokaManager::default();

    // Construct reqwest client with cache defaults and custom cache mode
    let client = ClientBuilder::new(Client::new())
        .with(Cache(HttpCache {
            mode: CacheMode::Default,
            manager: manager.clone(),
            options: HttpCacheOptions {
                cache_key: None,
                cache_options: None,
                cache_mode_fn: None,
                cache_bust: None,
                cache_status_headers: true,
            },
        }))
        .build();

    // Remote request and should cache
    client.get(url.clone()).send().await?;

    // Try to load cached object
    let data = manager.get(&format!("{}:{}", GET, &Url::parse(&url)?)).await?;
    assert!(data.is_some());

    let url = format!("{}/", &mock_server.uri());
    // To verify our endpoint receives the request rather than a cache hit
    client.get(url.clone()).with_extension(CacheMode::NoStore).send().await?;

    // Check no cache object was created
    let data = manager.get(&format!("{}:{}", GET, &Url::parse(&url)?)).await?;
    assert!(data.is_none());

    Ok(())
}

#[tokio::test]
async fn no_status_headers() -> Result<()> {
    let mock_server = MockServer::start().await;
    let m = build_mock(CACHEABLE_PUBLIC, TEST_BODY, 200, 1);
    let _mock_guard = mock_server.register_as_scoped(m).await;
    let url = format!("{}/test.css", &mock_server.uri());
    let manager = MokaManager::default();

    // Construct reqwest client with cache defaults and custom cache mode
    let client = ClientBuilder::new(Client::new())
        .with(Cache(HttpCache {
            mode: CacheMode::Default,
            manager: manager.clone(),
            options: HttpCacheOptions {
                cache_key: None,
                cache_options: None,
                cache_mode_fn: None,
                cache_bust: None,
                cache_status_headers: false,
            },
        }))
        .build();

    // Remote request and should cache
    let res = client.get(url.clone()).send().await?;

    // Try to load cached object
    let data = manager.get(&format!("{}:{}", GET, &Url::parse(&url)?)).await?;
    assert!(data.is_some());

    // Make sure the cache status headers aren't present in the response
    assert!(res.headers().get(XCACHELOOKUP).is_none());
    assert!(res.headers().get(XCACHE).is_none());

    Ok(())
}

#[tokio::test]
async fn cache_bust() -> Result<()> {
    let mock_server = MockServer::start().await;
    let m = build_mock(CACHEABLE_PUBLIC, TEST_BODY, 200, 2);
    let _mock_guard = mock_server.register_as_scoped(m).await;
    let url = format!("{}/", &mock_server.uri());
    let manager = MokaManager::default();

    // Construct reqwest client with cache defaults and custom cache mode
    let client = ClientBuilder::new(Client::new())
        .with(Cache(HttpCache {
            mode: CacheMode::Default,
            manager: manager.clone(),
            options: HttpCacheOptions {
                cache_key: None,
                cache_options: None,
                cache_mode_fn: None,
                cache_bust: Some(Arc::new(
                    |req: &http::request::Parts, _, _| {
                        if req.uri.path().ends_with("/bust-cache") {
                            vec![format!(
                                "{}:{}://{}:{}/",
                                GET,
                                req.uri.scheme_str().unwrap(),
                                req.uri.host().unwrap(),
                                req.uri.port_u16().unwrap_or(80)
                            )]
                        } else {
                            Vec::new()
                        }
                    },
                )),
                cache_status_headers: true,
            },
        }))
        .build();

    // Remote request and should cache
    client.get(url.clone()).send().await?;

    // Try to load cached object
    let data = manager.get(&format!("{}:{}", GET, &Url::parse(&url)?)).await?;
    assert!(data.is_some());

    // To verify our endpoint receives the request rather than a cache hit
    client.get(format!("{}/bust-cache", &mock_server.uri())).send().await?;

    // Check cache object was busted
    let data = manager.get(&format!("{}:{}", GET, &Url::parse(&url)?)).await?;
    assert!(data.is_none());

    Ok(())
}

#[tokio::test]
async fn delete_after_non_get_head_method_request() -> Result<()> {
    let mock_server = MockServer::start().await;
    let m = build_mock(CACHEABLE_PUBLIC, TEST_BODY, 200, 1);
    let _mock_guard = mock_server.register_as_scoped(m).await;
    let url = format!("{}/", &mock_server.uri());
    let manager = MokaManager::default();

    // Construct reqwest client with cache defaults
    let client = ClientBuilder::new(Client::new())
        .with(Cache(HttpCache {
            mode: CacheMode::Default,
            manager: manager.clone(),
            options: HttpCacheOptions::default(),
        }))
        .build();

    // Cold pass to load cache
    client.get(url.clone()).send().await?;

    // Try to load cached object
    let data = manager.get(&format!("{}:{}", GET, &Url::parse(&url)?)).await?;
    assert!(data.is_some());

    // Post request to make sure the cache object at the same resource was deleted
    client.post(url.clone()).send().await?;

    let data = manager.get(&format!("{}:{}", GET, &Url::parse(&url)?)).await?;
    assert!(data.is_none());

    Ok(())
}

/// A client caching into `manager` in `Default` mode.
fn cached_client(
    manager: MokaManager,
) -> reqwest_middleware::ClientWithMiddleware {
    ClientBuilder::new(Client::new())
        .with(Cache(HttpCache {
            mode: CacheMode::Default,
            manager,
            options: HttpCacheOptions::default(),
        }))
        .build()
}

/// `(stored response fresh, cookie, 304 ETag)` for a request with
/// `If-None-Match: "eb"` after a 200 for `cookie: s=a` with `Vary: cookie` and
/// `ETag: "ea"` was stored.
const CLIENT_CONDITIONAL: [(bool, Option<&str>, Option<&str>); 5] = [
    (true, Some("s=b"), Some("\"eb\"")),
    (true, None, Some("\"eb\"")),
    (true, Some("s=b"), Some("\"ea\"")),
    (true, Some("s=b"), None),
    // The stored response is for this request, but the 304 answers the
    // client's validator.
    (false, Some("s=a"), Some("\"eb\"")),
];

/// GHSA-786r-q9rp-86jf: the 304 to a request's own validator is passed on,
/// and the stored response is neither served for it nor stored under it.
#[tokio::test]
async fn client_conditional_304_is_passed_on() -> Result<()> {
    for (fresh, cookie, etag) in CLIENT_CONDITIONAL {
        let case = format!("fresh {fresh}, cookie {cookie:?}, etag {etag:?}");
        let mock_server = MockServer::start().await;
        let stored = Mock::given(method(GET))
            .respond_with(
                ResponseTemplate::new(200)
                    .insert_header(
                        "cache-control",
                        if fresh { "public, max-age=600" } else { "max-age=0" },
                    )
                    .insert_header("vary", "cookie")
                    .insert_header("etag", "\"ea\"")
                    .set_body_bytes(TEST_BODY),
            )
            .expect(1);
        let guard = mock_server.register_as_scoped(stored).await;
        let url = format!("{}/", mock_server.uri());
        let client = cached_client(MokaManager::default());
        let with_cookie = |req: reqwest_middleware::RequestBuilder| match cookie
        {
            Some(cookie) => req.header("cookie", cookie),
            None => req,
        };

        client.get(&url).header("cookie", "s=a").send().await?;
        drop(guard);
        let not_modified = match etag {
            Some(etag) => {
                ResponseTemplate::new(304).insert_header("etag", etag)
            }
            None => ResponseTemplate::new(304),
        };
        let guard = mock_server
            .register_as_scoped(
                Mock::given(method(GET))
                    .and(header("if-none-match", "\"eb\""))
                    .respond_with(not_modified)
                    .expect(1),
            )
            .await;
        let res =
            with_cookie(client.get(&url).header("if-none-match", "\"eb\""))
                .send()
                .await?;
        assert_eq!(res.status(), 304, "{case}");
        assert_eq!(res.headers()[XCACHE], "MISS", "{case}");
        assert_eq!(res.bytes().await?, "", "{case}");
        drop(guard);

        if fresh {
            let res = client.get(&url).header("cookie", "s=a").send().await?;
            assert_eq!(res.headers()[XCACHE], "HIT", "{case}");
            assert_eq!(res.bytes().await?, TEST_BODY, "{case}");
        }
        let _guard = mock_server
            .register_as_scoped(
                Mock::given(method(GET))
                    .respond_with(
                        ResponseTemplate::new(200).set_body_bytes("own"),
                    )
                    .expect(1),
            )
            .await;
        let res = with_cookie(client.get(&url)).send().await?;
        assert_eq!(res.bytes().await?, "own", "{case}");
    }
    Ok(())
}

/// `(status, cache-control, body stored afterwards)` for a full response to
/// the revalidation of a stored 200 with `must-revalidate`.
const FULL_RESPONSE_ON_REVALIDATION: [(u16, &str, Option<&[u8]>); 9] = [
    // A cacheable response replaces the stored one.
    (200, CACHEABLE_PUBLIC, Some(b"updated")),
    // Any other removes it.
    (200, "no-store", None),
    (302, CACHEABLE_PUBLIC, None),
    (401, CACHEABLE_PUBLIC, None),
    (403, CACHEABLE_PUBLIC, None),
    (404, CACHEABLE_PUBLIC, None),
    (410, CACHEABLE_PUBLIC, None),
    // A server error keeps it.
    (500, CACHEABLE_PUBLIC, Some(TEST_BODY)),
    (503, CACHEABLE_PUBLIC, Some(TEST_BODY)),
];

/// A full response to a revalidation is passed on, and replaces or removes
/// the stored response (RFC 9111 s4.3.3).
#[tokio::test]
async fn full_response_on_revalidation_replaces_entry() -> Result<()> {
    const ETAG: &str = "\"v1\"";
    for (status, cache_control, stored) in FULL_RESPONSE_ON_REVALIDATION {
        let mock_server = MockServer::start().await;
        Mock::given(method(GET))
            .and(header("if-none-match", ETAG))
            .respond_with(
                ResponseTemplate::new(status)
                    .insert_header("cache-control", cache_control)
                    .set_body_bytes("updated"),
            )
            .expect(1)
            .mount(&mock_server)
            .await;
        Mock::given(method(GET))
            .respond_with(
                ResponseTemplate::new(200)
                    .insert_header(
                        "cache-control",
                        "max-age=0, must-revalidate",
                    )
                    .insert_header("etag", ETAG)
                    .set_body_bytes(TEST_BODY),
            )
            .expect(1)
            .mount(&mock_server)
            .await;
        let url = format!("{}/", mock_server.uri());
        let manager = MokaManager::default();
        let client = cached_client(manager.clone());

        client.get(&url).send().await?;
        let res = client.get(&url).send().await?;
        assert_eq!(res.status(), status);
        assert_eq!(res.headers()[XCACHE], "MISS", "after a {status}");
        assert_eq!(res.bytes().await?, "updated", "after a {status}");
        let entry = manager.get(&format!("{GET}:{url}")).await?;
        assert_eq!(
            entry.map(|(res, _)| res.body),
            stored.map(<[u8]>::to_vec),
            "after a {status} with {cache_control}"
        );
    }
    Ok(())
}

/// `(stored cache-control, Vary mismatch, served stale)` when revalidating a
/// stale 200 fails.
const STALE_ON_ERROR: [(&str, bool, bool); 6] = [
    ("public, max-age=0", false, true),
    // These forbid serving it stale (a shared cache is the default).
    ("public, must-revalidate", false, false),
    ("public, no-cache", false, false),
    ("public, max-age=0, proxy-revalidate", false, false),
    ("public, s-maxage=0", false, false),
    // The stored response is for another variant.
    ("public, max-age=0", true, false),
];

/// Stores a stale 200, then revalidates it and gets a 500, or no response
/// once the server is gone. Either is passed on unless the stale response
/// may be served (RFC 9111 s4.2.4, s4.3.3).
#[tokio::test]
async fn stale_on_error_only_when_allowed() -> Result<()> {
    for (cache_control, vary, stale) in STALE_ON_ERROR {
        let case = format!("{cache_control:?}, vary {vary}");
        // Not pooled, so it stops listening when dropped.
        let mock_server = MockServer::builder().start().await;
        let m = Mock::given(method(GET))
            .respond_with(
                ResponseTemplate::new(200)
                    .insert_header("cache-control", cache_control)
                    .insert_header("vary", "x-user")
                    .set_body_bytes(TEST_BODY),
            )
            .expect(1);
        let guard = mock_server.register_as_scoped(m).await;
        let url = format!("{}/", mock_server.uri());
        let client = cached_client(MokaManager::default());
        let user = if vary { "b" } else { "a" };

        client.get(&url).header("x-user", "a").send().await?;
        drop(guard);
        let guard = mock_server
            .register_as_scoped(
                Mock::given(method(GET))
                    .respond_with(ResponseTemplate::new(500))
                    .expect(1),
            )
            .await;
        let res = client.get(&url).header("x-user", user).send().await?;
        assert_eq!(res.status(), if stale { 200 } else { 500 }, "{case}");
        assert_eq!(res.headers().contains_key("warning"), stale, "{case}");
        drop(guard);

        drop(mock_server);
        let res = client.get(&url).header("x-user", user).send().await;
        assert_eq!(res.is_ok(), stale, "{case}");
    }
    Ok(())
}
