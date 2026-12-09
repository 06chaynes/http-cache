#[cfg(any(
    feature = "manager-cacache",
    feature = "manager-redb",
    feature = "manager-moka",
    feature = "manager-foyer",
    feature = "rate-limiting"
))]
use crate::url_parse;
use crate::{
    CacheMode, HitOrMiss, HttpHeaders, HttpResponse, HttpVersion, Result, Url,
    error,
};
use http::{StatusCode, header::CACHE_CONTROL};

use std::str::FromStr;

#[cfg(any(
    feature = "manager-cacache",
    feature = "manager-redb",
    feature = "manager-moka",
    feature = "manager-foyer"
))]
const GET: &str = "GET";
const TEST_BODY: &[u8] = b"test";

#[test]
fn hit_miss() -> Result<()> {
    // Testing the Debug, Display, and Clone traits for the HitOrMiss ebnum
    let hit = HitOrMiss::HIT;
    assert_eq!(format!("{:?}", hit.clone()), "HIT");
    assert_eq!(hit.to_string(), "HIT".to_string(),);
    let miss = HitOrMiss::MISS;
    assert_eq!(format!("{:?}", miss.clone()), "MISS");
    assert_eq!(miss.to_string(), "MISS".to_string(),);
    Ok(())
}

#[test]
fn cache_mode() -> Result<()> {
    // Testing the Debug and Clone traits for the CacheMode enum
    let mode = CacheMode::Default;
    assert_eq!(mode.clone(), CacheMode::Default);
    assert_eq!(format!("{mode:?}"), "Default");
    Ok(())
}

#[test]
#[allow(clippy::default_constructed_unit_structs)]
fn test_errors() -> Result<()> {
    // Testing the Debug, Default, Display and Clone traits for the error types
    let bv = error::BadVersion::default();
    assert_eq!(format!("{:?}", bv.clone()), "BadVersion",);
    assert_eq!(bv.to_string(), "Unknown HTTP version".to_string(),);
    let bh = error::BadHeader::default();
    assert_eq!(format!("{:?}", bh.clone()), "BadHeader",);
    assert_eq!(bh.to_string(), "Error parsing header value".to_string(),);
    Ok(())
}

#[test]
fn response_methods_work() -> Result<()> {
    let url = Url::from_str("http://example.com")?;
    let mut res = HttpResponse {
        body: TEST_BODY.to_vec(),
        headers: HttpHeaders::new(),
        status: 200,
        url: url.clone(),
        version: HttpVersion::Http11,
        metadata: Some(b"Metadata".to_vec()),
    };
    // Verify debug output contains expected fields without checking exact format
    // (URL debug representation differs between url and ada-url crates)
    let debug = format!("{:?}", res.clone());
    assert!(debug.contains("HttpResponse"));
    assert!(debug.contains("body: [116, 101, 115, 116]"));
    assert!(debug.contains("status: 200"));
    assert!(debug.contains("example.com"));
    assert!(debug.contains("Http11"));
    res.add_warning(&url, 112, "Test Warning");
    let code = res.warning_code();
    assert!(code.is_some());
    assert_eq!(code.unwrap(), 112);
    res.remove_warning();
    let code = res.warning_code();
    assert!(code.is_none());
    let http_res = http::Response::builder()
        .header(CACHE_CONTROL.as_str(), "must-revalidate")
        .status(StatusCode::OK)
        .body(())?;
    let parts = http_res.into_parts().0;
    let cloned_headers = parts.headers.clone();
    res.update_headers(&parts)?;
    assert_eq!(res.parts()?.headers, cloned_headers);
    Ok(())
}

#[test]
fn update_headers_keeps_headers_with_unconvertible_values() -> Result<()> {
    let url = Url::from_str("http://example.com")?;
    let mut res = HttpResponse {
        body: TEST_BODY.to_vec(),
        headers: HttpHeaders::new(),
        status: 200,
        url,
        version: HttpVersion::Http11,
        metadata: None,
    };
    res.headers
        .insert("content-disposition".to_string(), "attachment".to_string());
    res.headers.insert("etag".to_string(), "\"old\"".to_string());
    let mut parts =
        http::Response::builder().status(304).body(()).unwrap().into_parts().0;
    parts.headers.insert(
        "content-disposition",
        http::HeaderValue::from_bytes(b"attachment; filename=\"na\xEFve.pdf\"")
            .unwrap(),
    );
    parts.headers.insert("etag", http::HeaderValue::from_static("\"new\""));
    res.update_headers(&parts)?;
    // Unconvertible value: cached header survives instead of vanishing.
    assert_eq!(
        res.headers.get("content-disposition").map(String::as_str),
        Some("attachment")
    );
    // Convertible value: replaced as before.
    assert_eq!(res.headers.get("etag").map(String::as_str), Some("\"new\""));
    Ok(())
}

#[test]
fn version_http() -> Result<()> {
    assert_eq!(format!("{:?}", HttpVersion::Http09), "Http09");
    assert_eq!(format!("{}", HttpVersion::Http09), "HTTP/0.9");
    assert_eq!(format!("{:?}", HttpVersion::Http10), "Http10");
    assert_eq!(format!("{}", HttpVersion::Http10), "HTTP/1.0");
    assert_eq!(format!("{:?}", HttpVersion::Http11), "Http11");
    assert_eq!(format!("{}", HttpVersion::Http11), "HTTP/1.1");
    assert_eq!(format!("{:?}", HttpVersion::H2), "H2");
    assert_eq!(format!("{}", HttpVersion::H2), "HTTP/2.0");
    assert_eq!(format!("{:?}", HttpVersion::H3), "H3");
    assert_eq!(format!("{}", HttpVersion::H3), "HTTP/3.0");
    Ok(())
}

#[test]
fn can_convert_versions_from_http() -> Result<()> {
    let v: HttpVersion = http::Version::HTTP_09.try_into()?;
    assert_eq!(v, HttpVersion::Http09);
    let v: http::Version = HttpVersion::Http09.into();
    assert_eq!(v, http::Version::HTTP_09);

    let v: HttpVersion = http::Version::HTTP_10.try_into()?;
    assert_eq!(v, HttpVersion::Http10);
    let v: http::Version = HttpVersion::Http10.into();
    assert_eq!(v, http::Version::HTTP_10);

    let v: HttpVersion = http::Version::HTTP_11.try_into()?;
    assert_eq!(v, HttpVersion::Http11);
    let v: http::Version = HttpVersion::Http11.into();
    assert_eq!(v, http::Version::HTTP_11);

    let v: HttpVersion = http::Version::HTTP_2.try_into()?;
    assert_eq!(v, HttpVersion::H2);
    let v: http::Version = HttpVersion::H2.into();
    assert_eq!(v, http::Version::HTTP_2);

    let v: HttpVersion = http::Version::HTTP_3.try_into()?;
    assert_eq!(v, HttpVersion::H3);
    let v: http::Version = HttpVersion::H3.into();
    assert_eq!(v, http::Version::HTTP_3);
    Ok(())
}

#[cfg(all(test, feature = "with-http-types"))]
mod with_http_types {
    use super::*;

    #[test]
    fn can_convert_versions_from_http_types() -> Result<()> {
        let v: HttpVersion = http_types::Version::Http0_9.try_into()?;
        assert_eq!(v, HttpVersion::Http09);
        let v: http_types::Version = HttpVersion::Http09.into();
        assert_eq!(v, http_types::Version::Http0_9);

        let v: HttpVersion = http_types::Version::Http1_0.try_into()?;
        assert_eq!(v, HttpVersion::Http10);
        let v: http_types::Version = HttpVersion::Http10.into();
        assert_eq!(v, http_types::Version::Http1_0);

        let v: HttpVersion = http_types::Version::Http1_1.try_into()?;
        assert_eq!(v, HttpVersion::Http11);
        let v: http_types::Version = HttpVersion::Http11.into();
        assert_eq!(v, http_types::Version::Http1_1);

        let v: HttpVersion = http_types::Version::Http2_0.try_into()?;
        assert_eq!(v, HttpVersion::H2);
        let v: http_types::Version = HttpVersion::H2.into();
        assert_eq!(v, http_types::Version::Http2_0);

        let v: HttpVersion = http_types::Version::Http3_0.try_into()?;
        assert_eq!(v, HttpVersion::H3);
        let v: http_types::Version = HttpVersion::H3.into();
        assert_eq!(v, http_types::Version::Http3_0);
        Ok(())
    }
}

#[cfg(feature = "manager-cacache")]
mod with_cacache {

    use super::*;
    use crate::{CACacheManager, CacheManager};

    use http_cache_semantics::CachePolicy;

    #[tokio::test]
    async fn cacache() -> Result<()> {
        let url = url_parse("http://example.com")?;
        let cache_dir = tempfile::tempdir().unwrap();
        let manager = CACacheManager::new(cache_dir.path().to_path_buf(), true);
        let http_res = HttpResponse {
            body: TEST_BODY.to_vec(),
            headers: Default::default(),
            status: 200,
            url: url.clone(),
            version: HttpVersion::Http11,
            metadata: Some(b"Metadata".to_vec()),
        };
        let req = http::Request::get("http://example.com").body(())?;
        let res =
            http::Response::builder().status(200).body(TEST_BODY.to_vec())?;
        let policy = CachePolicy::new(&req, &res);
        manager
            .put(format!("{}:{}", GET, url), http_res.clone(), policy.clone())
            .await?;
        let data = manager.get(&format!("{}:{}", GET, url)).await?;
        assert!(data.is_some());
        let test_data = data.unwrap();
        assert_eq!(test_data.0.body, TEST_BODY);
        assert_eq!(test_data.0.metadata, Some(b"Metadata".to_vec()));
        let clone = manager.clone();
        let clonedata = clone.get(&format!("{}:{}", GET, url)).await?;
        assert!(clonedata.is_some());
        assert_eq!(clonedata.unwrap().0.body, TEST_BODY);
        manager.delete(&format!("{}:{}", GET, url)).await?;
        let data = manager.get(&format!("{}:{}", GET, url)).await?;
        assert!(data.is_none());

        manager.put(format!("{}:{}", GET, url), http_res, policy).await?;
        manager.clear().await?;
        let data = manager.get(&format!("{}:{}", GET, url)).await?;
        assert!(data.is_none());
        Ok(())
    }

    #[tokio::test]
    async fn cacache_corrupt_data_returns_none() -> Result<()> {
        let cache_dir = tempfile::tempdir().unwrap();
        let manager = CACacheManager::new(cache_dir.path().to_path_buf(), true);
        let key = "GET:http://example.com/corrupt";

        // Write corrupt data directly to the cache
        cacache::write(
            &cache_dir.path().to_path_buf(),
            key,
            b"not valid serialized data",
        )
        .await?;

        // get() should return Ok(None) instead of an error
        let result = manager.get(key).await?;
        assert!(result.is_none());
        Ok(())
    }
}

// Migration tests: bincode (0.16/0.21) -> postcard (1.0-alpha) with compat features
#[cfg(all(
    feature = "manager-cacache",
    feature = "manager-cacache-bincode",
    feature = "http-headers-compat"
))]
mod cacache_bincode_migration {
    use super::*;
    use crate::{CACacheManager, CacheManager, HttpVersion};

    use http_cache_semantics::CachePolicy;
    use serde::Serialize;
    use std::collections::HashMap;
    use std::str::FromStr;

    // Matches the Store struct from http-cache 0.21.0 (bincode era).
    // This is intentionally a local copy of the internal struct to test
    // the real-world migration path as a black-box test.
    #[derive(Serialize)]
    struct LegacyStore {
        response: LegacyTestResponse,
        policy: CachePolicy,
    }

    // Matches HttpResponse from http-cache 0.21.0 (no metadata field,
    // headers as HashMap<String, String>).
    #[derive(Serialize)]
    struct LegacyTestResponse {
        body: Vec<u8>,
        headers: HashMap<String, String>,
        status: u16,
        url: Url,
        version: HttpVersion,
    }

    #[tokio::test]
    async fn cacache_bincode_to_postcard_migration() -> Result<()> {
        let url = Url::from_str("http://example.com/legacy")?;
        let cache_dir = tempfile::tempdir().unwrap();
        let manager = CACacheManager::new(cache_dir.path().to_path_buf(), true);
        let cache_key = format!("GET:{}", url);

        // Construct a legacy bincode payload matching what 0.16/0.21 wrote
        let mut headers = HashMap::new();
        headers
            .insert("content-type".to_string(), "application/json".to_string());
        headers.insert("cache-control".to_string(), "max-age=3600".to_string());

        let legacy_response = LegacyTestResponse {
            body: b"legacy cached body".to_vec(),
            headers,
            status: 200,
            url: url.clone(),
            version: HttpVersion::Http11,
        };

        let req = http::Request::get("http://example.com/legacy").body(())?;
        let res = http::Response::builder()
            .status(200)
            .header("cache-control", "max-age=3600")
            .body(b"legacy cached body".to_vec())?;
        let policy = CachePolicy::new(&req, &res);

        let legacy_store = LegacyStore { response: legacy_response, policy };

        // Serialize with bincode (exactly as old code would have)
        let bytes = bincode::serialize(&legacy_store).unwrap();

        // Write directly to cacache (bypassing the manager's put())
        cacache::write(&cache_dir.path().to_path_buf(), &cache_key, bytes)
            .await?;

        // Read it back via the manager (postcard first, then bincode fallback)
        let data = manager.get(&cache_key).await?;
        assert!(
            data.is_some(),
            "Bincode fallback should successfully deserialize legacy entry"
        );

        let (response, _policy) = data.unwrap();
        assert_eq!(response.body, b"legacy cached body");
        assert_eq!(response.status, 200);
        assert_eq!(response.url, url);
        assert_eq!(response.version, HttpVersion::Http11);
        // Legacy entries have no metadata field
        assert!(response.metadata.is_none());

        Ok(())
    }

    #[tokio::test]
    async fn cacache_bincode_migration_preserves_headers() -> Result<()> {
        let url = Url::from_str("http://example.com/headers")?;
        let cache_dir = tempfile::tempdir().unwrap();
        let manager = CACacheManager::new(cache_dir.path().to_path_buf(), true);
        let cache_key = format!("GET:{}", url);

        let mut headers = HashMap::new();
        headers.insert("content-type".to_string(), "text/html".to_string());
        headers.insert("x-custom".to_string(), "value123".to_string());

        let legacy_response = LegacyTestResponse {
            body: b"<html>test</html>".to_vec(),
            headers,
            status: 200,
            url: url.clone(),
            version: HttpVersion::Http11,
        };

        let req = http::Request::get("http://example.com/headers").body(())?;
        let res = http::Response::builder()
            .status(200)
            .header("cache-control", "max-age=3600")
            .body(b"<html>test</html>".to_vec())?;
        let policy = CachePolicy::new(&req, &res);

        let legacy_store = LegacyStore { response: legacy_response, policy };
        let bytes = bincode::serialize(&legacy_store).unwrap();

        cacache::write(&cache_dir.path().to_path_buf(), &cache_key, bytes)
            .await?;

        let data = manager.get(&cache_key).await?;
        assert!(data.is_some());

        let (response, _) = data.unwrap();
        assert_eq!(
            response.headers.get("content-type"),
            Some(&"text/html".to_string())
        );
        assert_eq!(
            response.headers.get("x-custom"),
            Some(&"value123".to_string())
        );

        Ok(())
    }
}

// Test graceful degradation: bincode entries are treated as cache misses
// when only postcard is enabled (no bincode compat features).
#[cfg(all(
    feature = "manager-cacache",
    not(feature = "manager-cacache-bincode")
))]
mod cacache_bincode_graceful_miss {
    use super::*;
    use crate::{CACacheManager, CacheManager};

    #[tokio::test]
    async fn cacache_bincode_entry_read_without_compat_feature() -> Result<()> {
        let cache_dir = tempfile::tempdir().unwrap();
        let manager = CACacheManager::new(cache_dir.path().to_path_buf(), true);
        let key = "GET:http://example.com/legacy-miss";

        // Write data that looks like a bincode-serialized Store.
        // Without the bincode feature, postcard deserialization will fail
        // and the manager should return Ok(None).
        //
        // We use actual bincode serialization via the dev-dependency to
        // produce realistic bytes (not just garbage data — the corrupt_data
        // test already covers that).
        use serde::Serialize;
        use std::collections::HashMap;
        use std::str::FromStr;

        #[derive(Serialize)]
        struct FakeStore {
            response: FakeResponse,
            policy: http_cache_semantics::CachePolicy,
        }

        #[derive(Serialize)]
        struct FakeResponse {
            body: Vec<u8>,
            headers: HashMap<String, String>,
            status: u16,
            url: Url,
            version: HttpVersion,
        }

        let url = Url::from_str("http://example.com/legacy-miss")?;
        let req =
            http::Request::get("http://example.com/legacy-miss").body(())?;
        let res = http::Response::builder()
            .status(200)
            .header("cache-control", "max-age=3600")
            .body(b"old data".to_vec())?;
        let policy = http_cache_semantics::CachePolicy::new(&req, &res);

        let fake_store = FakeStore {
            response: FakeResponse {
                body: b"old data".to_vec(),
                headers: HashMap::new(),
                status: 200,
                url,
                version: HttpVersion::Http11,
            },
            policy,
        };

        let bytes = bincode::serialize(&fake_store).unwrap();
        cacache::write(&cache_dir.path().to_path_buf(), key, bytes).await?;

        // Should return Ok(None) — graceful miss, no crash
        let result = manager.get(key).await?;
        assert!(
            result.is_none(),
            "Bincode entry should be a cache miss without compat features"
        );

        Ok(())
    }
}

#[cfg(feature = "manager-redb")]
mod with_redb {

    use super::*;
    use crate::{CacheManager, RedbManager};

    use http_cache_semantics::CachePolicy;
    use redb::{Database, ReadableDatabase, ReadableTable, TableHandle};
    use std::sync::Arc;

    fn sample_response(url: &Url) -> HttpResponse {
        HttpResponse {
            body: TEST_BODY.to_vec(),
            headers: Default::default(),
            status: 200,
            url: url.clone(),
            version: HttpVersion::Http11,
            metadata: Some(b"Metadata".to_vec()),
        }
    }

    fn sample_policy() -> Result<CachePolicy> {
        let req = http::Request::get("http://example.com").body(())?;
        let res =
            http::Response::builder().status(200).body(TEST_BODY.to_vec())?;
        Ok(CachePolicy::new(&req, &res))
    }

    #[tokio::test]
    async fn redb() -> Result<()> {
        let url = url_parse("http://example.com")?;
        let cache_dir = tempfile::tempdir().unwrap();
        let manager = RedbManager::new(cache_dir.path().join("cache.redb"))?;
        let http_res = sample_response(&url);
        let policy = sample_policy()?;
        manager
            .put(format!("{}:{}", GET, url), http_res.clone(), policy.clone())
            .await?;
        let data = manager.get(&format!("{}:{}", GET, url)).await?;
        assert!(data.is_some());
        let test_data = data.unwrap();
        assert_eq!(test_data.0.body, TEST_BODY);
        assert_eq!(test_data.0.metadata, Some(b"Metadata".to_vec()));
        // The CachePolicy round-trips through postcard intact.
        assert_eq!(test_data.1.is_storable(), policy.is_storable());
        let clone = manager.clone();
        let clonedata = clone.get(&format!("{}:{}", GET, url)).await?;
        assert!(clonedata.is_some());
        assert_eq!(clonedata.unwrap().0.body, TEST_BODY);
        manager.delete(&format!("{}:{}", GET, url)).await?;
        let data = manager.get(&format!("{}:{}", GET, url)).await?;
        assert!(data.is_none());

        manager.put(format!("{}:{}", GET, url), http_res, policy).await?;
        manager.clear().await?;
        let data = manager.get(&format!("{}:{}", GET, url)).await?;
        assert!(data.is_none());
        // Clone shares the same live database, so it sees the clear too.
        assert!(clone.get(&format!("{}:{}", GET, url)).await?.is_none());
        Ok(())
    }

    // Persistence across instances is the key property over in-memory managers:
    // a fresh manager opening the same file must see previously stored entries.
    #[tokio::test]
    async fn redb_persists_across_instances() -> Result<()> {
        let url = url_parse("http://example.com/persist")?;
        let cache_dir = tempfile::tempdir().unwrap();
        let db_path = cache_dir.path().join("cache.redb");
        let key = format!("{}:{}", GET, url);
        let policy = sample_policy()?;

        {
            let manager = RedbManager::new(&db_path)?;
            manager.put(key.clone(), sample_response(&url), policy).await?;
            // drop releases redb's exclusive file lock
        }

        let manager = RedbManager::new(&db_path)?;
        let data = manager.get(&key).await?;
        assert!(data.is_some(), "entry should persist across instances");
        assert_eq!(data.unwrap().0.body, TEST_BODY);
        Ok(())
    }

    // Writes are committed without fsync and made durable every 64 writes
    // and on drop; entries stored under either path must survive a reopen.
    #[tokio::test]
    async fn redb_batched_writes_persist_across_instances() -> Result<()> {
        let url = url_parse("http://example.com/flush")?;
        let cache_dir = tempfile::tempdir().unwrap();
        let db_path = cache_dir.path().join("cache.redb");
        let policy = sample_policy()?;

        {
            let manager = RedbManager::new(&db_path)?;
            for i in 0..65 {
                manager
                    .put(
                        format!("{}:{}/{}", GET, url, i),
                        sample_response(&url),
                        policy.clone(),
                    )
                    .await?;
            }
        }

        let manager = RedbManager::new(&db_path)?;
        for i in 0..65 {
            assert!(
                manager.get(&format!("{}:{}/{}", GET, url, i)).await?.is_some(),
                "entry {i} should persist across instances"
            );
        }
        Ok(())
    }

    // An undecodable stored entry must be treated as a cache miss, not an
    // error (mirrors the corrupt-data tests of the other managers).
    #[tokio::test]
    async fn redb_corrupt_data_returns_none() -> Result<()> {
        let cache_dir = tempfile::tempdir().unwrap();
        let db_path = cache_dir.path().join("cache.redb");
        let key = "GET:http://example.com/corrupt";

        // Initialize the database + table via the manager, then drop it to
        // release redb's exclusive file lock.
        drop(RedbManager::new(&db_path)?);

        // Write undecodable bytes for the key directly into the same table the
        // manager reads from.
        {
            let db = Database::create(&db_path)?;
            let write_txn = db.begin_write()?;
            {
                let mut table =
                    write_txn.open_table(crate::managers::redb::TABLE)?;
                table.insert(key, b"not valid postcard data".as_slice())?;
            }
            write_txn.commit()?;
        }

        let manager = RedbManager::new(&db_path)?;
        let result = manager.get(key).await?;
        assert!(result.is_none());
        Ok(())
    }

    // A database in a directory that lasts as long as the returned guard.
    fn temp_db() -> Result<(tempfile::TempDir, Arc<Database>)> {
        let cache_dir = tempfile::tempdir().unwrap();
        let db = Database::create(cache_dir.path().join("cache.redb"))?;
        Ok((cache_dir, Arc::new(db)))
    }

    fn limited(db: &Arc<Database>, max_bytes: u64) -> Result<RedbManager> {
        RedbManager::from_database_with_max_bytes(db.clone(), 64, max_bytes)
    }

    async fn put_sample(
        manager: &RedbManager,
        key: &str,
        policy: &CachePolicy,
    ) -> Result<()> {
        let url = url_parse("http://example.com")?;
        manager.put(key.into(), sample_response(&url), policy.clone()).await?;
        Ok(())
    }

    // The keys of the entry table, of the index and in write order, and the
    // recorded total, read straight from the tables.
    struct LimitState {
        entries: Vec<String>,
        index: Vec<String>,
        order: Vec<String>,
        total: u64,
    }

    fn limit_state(db: &Database) -> Result<LimitState> {
        use crate::managers::redb::TABLES;

        let txn = db.begin_write()?;
        let mut entries = Vec::new();
        for entry in txn.open_table(TABLES.entries)?.iter()? {
            entries.push(entry?.0.value().to_string());
        }
        let mut index = Vec::new();
        for entry in txn.open_table(TABLES.index)?.iter()? {
            index.push(entry?.0.value().to_string());
        }
        let mut order = Vec::new();
        for entry in txn.open_table(TABLES.order)?.iter()? {
            order.push(entry?.1.value().to_string());
        }
        let total = txn
            .open_table(TABLES.bytes)?
            .get(())?
            .map_or(0, |total| total.value());
        Ok(LimitState { entries, index, order, total })
    }

    // Asserts that the entry and index tables hold exactly the keys in
    // `written`, listed oldest first, and that `total` bytes are recorded.
    fn assert_limited(
        db: &Database,
        written: &[&str],
        total: u64,
    ) -> Result<()> {
        let mut state = limit_state(db)?;
        assert_eq!(state.order, written);
        state.order.sort();
        assert_eq!(state.entries, state.order);
        assert_eq!(state.index, state.order);
        assert_eq!(state.total, total);
        Ok(())
    }

    // Changes the entry table only, as a version without size limits would:
    // removes `key`, or stores a copy of the entry `from` under it.
    fn change_unindexed(
        db: &Database,
        key: &str,
        from: Option<&str>,
    ) -> Result<()> {
        let txn = db.begin_write()?;
        {
            let mut table = txn.open_table(crate::managers::redb::TABLE)?;
            match from {
                Some(from) => {
                    let entry = table.get(from)?.unwrap().value().to_vec();
                    table.insert(key, entry.as_slice())?;
                }
                None => {
                    table.remove(key)?;
                }
            }
        }
        txn.commit()?;
        Ok(())
    }

    #[tokio::test]
    async fn redb_max_bytes_evicts_oldest_written() -> Result<()> {
        let (cache_dir, db) = temp_db()?;
        let policy = sample_policy()?;

        let manager = limited(&db, u64::MAX)?;
        put_sample(&manager, "a", &policy).await?;
        let size = limit_state(&db)?.total;
        put_sample(&manager, "b", &policy).await?;
        put_sample(&manager, "c", &policy).await?;
        drop(manager);

        // A lower limit applies to the entries already stored.
        let manager = limited(&db, 2 * size)?;
        assert_limited(&db, &["b", "c"], 2 * size)?;

        // Storing a key again makes it the newest entry.
        put_sample(&manager, "b", &policy).await?;
        assert_limited(&db, &["c", "b"], 2 * size)?;
        put_sample(&manager, "d", &policy).await?;
        assert_limited(&db, &["b", "d"], 2 * size)?;
        assert!(manager.get("c").await?.is_none());

        manager.delete("b").await?;
        assert_limited(&db, &["d"], size)?;
        drop(manager);
        drop(db);

        let db =
            Arc::new(Database::create(cache_dir.path().join("cache.redb"))?);
        let manager = limited(&db, 2 * size)?;
        assert_limited(&db, &["d"], size)?;
        assert!(manager.get("d").await?.is_some());

        // An entry over the limit is not stored and the entry it would have
        // replaced is removed.
        let mut large = sample_response(&url_parse("http://example.com")?);
        large.body = vec![0; 2 * size as usize];
        manager.put("d".into(), large, policy.clone()).await?;
        assert_limited(&db, &[], 0)?;
        assert!(manager.get("d").await?.is_none());

        put_sample(&manager, "e", &policy).await?;
        manager.clear().await?;
        put_sample(&manager, "f", &policy).await?;
        assert_limited(&db, &["f"], size)?;
        Ok(())
    }

    // Entries stored without a limit are not indexed, so the index is
    // dropped by an unlimited manager and rebuilt by the next limited one.
    #[tokio::test]
    async fn redb_max_bytes_can_be_switched_on_and_off() -> Result<()> {
        fn table_names(db: &Database) -> Result<Vec<String>> {
            let txn = db.begin_read()?;
            Ok(txn.list_tables()?.map(|t| t.name().to_string()).collect())
        }

        let (_cache_dir, db) = temp_db()?;
        let policy = sample_policy()?;

        let manager = RedbManager::from_database(db.clone())?;
        put_sample(&manager, "a", &policy).await?;
        put_sample(&manager, "b", &policy).await?;
        drop(manager);
        assert_eq!(table_names(&db)?, ["http_cache_v1"]);

        let manager = limited(&db, u64::MAX)?;
        let size = limit_state(&db)?.total / 2;
        assert_limited(&db, &["a", "b"], 2 * size)?;
        put_sample(&manager, "c", &policy).await?;
        drop(manager);

        let manager = RedbManager::from_database(db.clone())?;
        assert_eq!(table_names(&db)?, ["http_cache_v1"]);
        put_sample(&manager, "d", &policy).await?;
        drop(manager);

        // Write order is unknown after a rebuild, so entries go in key order.
        drop(limited(&db, 2 * size)?);
        assert_limited(&db, &["c", "d"], 2 * size)?;
        Ok(())
    }

    // Entries changed without the index while a limited manager is open are
    // not counted, and the limit still holds for the indexed ones.
    #[tokio::test]
    async fn redb_max_bytes_holds_when_entries_change_unindexed() -> Result<()>
    {
        let (_cache_dir, db) = temp_db()?;
        let policy = sample_policy()?;

        let manager = limited(&db, u64::MAX)?;
        put_sample(&manager, "a", &policy).await?;
        let size = limit_state(&db)?.total;
        drop(manager);
        let manager = limited(&db, 2 * size)?;
        put_sample(&manager, "b", &policy).await?;
        change_unindexed(&db, "a", None)?;
        change_unindexed(&db, "x", Some("b"))?;

        // The row of the missing entry "a" is the oldest: evicting it frees
        // the size recorded for it and leaves "b" in place.
        put_sample(&manager, "c", &policy).await?;
        let state = limit_state(&db)?;
        assert_eq!(state.entries, ["b", "c", "x"]);
        assert_eq!(state.index, ["b", "c"]);
        assert_eq!(state.order, ["b", "c"]);
        assert_eq!(state.total, 2 * size);

        // Storing the unindexed "x" indexes it without counting it twice.
        put_sample(&manager, "x", &policy).await?;
        assert_limited(&db, &["c", "x"], 2 * size)?;

        // Deleting a key whose entry is already gone removes its row.
        change_unindexed(&db, "c", None)?;
        change_unindexed(&db, "y", Some("x"))?;
        manager.delete("c").await?;
        manager.delete("y").await?;
        assert_limited(&db, &["x"], size)?;
        Ok(())
    }

    // Entries stored or removed without the index while no limited manager
    // was open are indexed again, in key order, by the next one.
    #[tokio::test]
    async fn redb_max_bytes_reindexes_changed_entries_on_open() -> Result<()> {
        let (_cache_dir, db) = temp_db()?;
        let policy = sample_policy()?;

        let manager = limited(&db, u64::MAX)?;
        put_sample(&manager, "c", &policy).await?;
        let size = limit_state(&db)?.total;
        put_sample(&manager, "b", &policy).await?;
        drop(manager);

        // One entry fewer than the index has rows.
        change_unindexed(&db, "c", None)?;
        drop(limited(&db, u64::MAX)?);
        assert_limited(&db, &["b"], size)?;

        // Two entries more, which takes the cache over the limit.
        change_unindexed(&db, "a", Some("b"))?;
        change_unindexed(&db, "d", Some("b"))?;
        drop(limited(&db, 2 * size)?);
        assert_limited(&db, &["b", "d"], 2 * size)?;
        Ok(())
    }

    // An entry larger than the limit that is already stored is removed at
    // open, and the entries written before it are kept.
    #[tokio::test]
    async fn redb_max_bytes_removes_only_oversized_entries_on_open()
    -> Result<()> {
        let url = url_parse("http://example.com")?;
        let policy = sample_policy()?;
        let keys = ["a", "b", "c", "d"];
        for indexed in [true, false] {
            for oversized in keys {
                let (_cache_dir, db) = temp_db()?;
                let manager = limited(&db, u64::MAX)?;
                put_sample(&manager, "size", &policy).await?;
                let size = limit_state(&db)?.total;
                manager.delete("size").await?;
                drop(manager);

                let manager = if indexed {
                    limited(&db, u64::MAX)?
                } else {
                    RedbManager::from_database(db.clone())?
                };
                for key in keys {
                    let mut response = sample_response(&url);
                    if key == oversized {
                        response.body = vec![0; 4 * size as usize];
                    }
                    manager.put(key.into(), response, policy.clone()).await?;
                }
                drop(manager);

                drop(limited(&db, 3 * size)?);
                let kept: Vec<&str> =
                    keys.into_iter().filter(|key| *key != oversized).collect();
                assert_limited(&db, &kept, 3 * size)?;
            }
        }

        // An entry of exactly the limit is not oversized.
        let (_cache_dir, db) = temp_db()?;
        let manager = limited(&db, u64::MAX)?;
        put_sample(&manager, "a", &policy).await?;
        let size = limit_state(&db)?.total;
        put_sample(&manager, "b", &policy).await?;
        drop(manager);
        drop(limited(&db, size)?);
        assert_limited(&db, &["b"], size)?;
        Ok(())
    }

    // The manager needs no tokio reactor: drive it on a non-tokio executor
    // (smol, as used by http-cache-ureq / Bevy) with no tokio runtime present.
    #[test]
    fn redb_works_without_tokio_runtime() -> Result<()> {
        smol::block_on(async {
            let url = url_parse("http://example.com/smol")?;
            let cache_dir = tempfile::tempdir().unwrap();
            let manager =
                RedbManager::new(cache_dir.path().join("cache.redb"))?;
            let key = format!("{}:{}", GET, url);
            let policy = sample_policy()?;
            manager.put(key.clone(), sample_response(&url), policy).await?;
            let data = manager.get(&key).await?;
            assert!(data.is_some());
            assert_eq!(data.unwrap().0.body, TEST_BODY);
            Ok(())
        })
    }
}

#[cfg(feature = "manager-moka")]
mod with_moka {
    use super::*;
    use crate::{CacheManager, MokaManager};

    use http_cache_semantics::CachePolicy;
    use std::sync::Arc;

    #[tokio::test]
    async fn moka() -> Result<()> {
        // Added to test custom Debug impl
        let mm = MokaManager::default();
        assert_eq!(format!("{:?}", mm.clone()), "MokaManager { .. }",);
        let url = url_parse("http://example.com")?;
        let manager = Arc::new(mm);
        let http_res = HttpResponse {
            body: TEST_BODY.to_vec(),
            headers: Default::default(),
            status: 200,
            url: url.clone(),
            version: HttpVersion::Http11,
            metadata: Some(b"Metadata".to_vec()),
        };
        let req = http::Request::get("http://example.com").body(())?;
        let res =
            http::Response::builder().status(200).body(TEST_BODY.to_vec())?;
        let policy = CachePolicy::new(&req, &res);
        manager
            .put(format!("{}:{}", GET, url), http_res.clone(), policy.clone())
            .await?;
        let data = manager.get(&format!("{}:{}", GET, url)).await?;
        assert!(data.is_some());
        let response = data.unwrap();
        assert_eq!(response.0.body, TEST_BODY);
        assert_eq!(response.0.metadata, Some(b"Metadata".to_vec()));
        let clone = manager.clone();
        let clonedata = clone.get(&format!("{}:{}", GET, url)).await?;
        assert!(clonedata.is_some());
        let response = clonedata.unwrap();
        assert_eq!(response.0.body, TEST_BODY);
        assert_eq!(response.0.metadata, Some(b"Metadata".to_vec()));
        manager.delete(&format!("{}:{}", GET, url)).await?;
        let data = manager.get(&format!("{}:{}", GET, url)).await?;
        assert!(data.is_none());

        manager.put(format!("{}:{}", GET, url), http_res, policy).await?;
        manager.clear().await?;
        let data = manager.get(&format!("{}:{}", GET, url)).await?;
        assert!(data.is_none());
        Ok(())
    }

    #[tokio::test]
    async fn moka_corrupt_data_returns_none() -> Result<()> {
        let manager = MokaManager::default();
        let key = "GET:http://example.com/corrupt";

        // Write corrupt data directly to the cache
        manager
            .cache
            .insert(
                key.to_string(),
                Arc::new(b"not valid serialized data".to_vec()),
            )
            .await;
        manager.cache.run_pending_tasks().await;

        // get() should return Ok(None) instead of an error
        let result = manager.get(key).await?;
        assert!(result.is_none());
        Ok(())
    }
}

#[cfg(feature = "manager-foyer")]
mod with_foyer {
    use super::*;
    use crate::{CacheManager, FoyerManager};

    use http_cache_semantics::CachePolicy;
    use std::sync::Arc;

    #[tokio::test]
    async fn foyer() -> Result<()> {
        // Added to test custom Debug impl
        let fm = FoyerManager::in_memory(100).await?;
        assert_eq!(format!("{:?}", fm.clone()), "FoyerManager { .. }",);
        let url = url_parse("http://example.com")?;
        let manager = Arc::new(fm);
        let http_res = HttpResponse {
            body: TEST_BODY.to_vec(),
            headers: Default::default(),
            status: 200,
            url: url.clone(),
            version: HttpVersion::Http11,
            metadata: Some(b"Metadata".to_vec()),
        };
        let req = http::Request::get("http://example.com").body(())?;
        let res =
            http::Response::builder().status(200).body(TEST_BODY.to_vec())?;
        let policy = CachePolicy::new(&req, &res);
        manager
            .put(format!("{}:{}", GET, url), http_res.clone(), policy.clone())
            .await?;
        let data = manager.get(&format!("{}:{}", GET, url)).await?;
        assert!(data.is_some());
        let response = data.unwrap();
        assert_eq!(response.0.body, TEST_BODY);
        assert_eq!(response.0.metadata, Some(b"Metadata".to_vec()));
        let clone = manager.clone();
        let clonedata = clone.get(&format!("{}:{}", GET, url)).await?;
        assert!(clonedata.is_some());
        let response = clonedata.unwrap();
        assert_eq!(response.0.body, TEST_BODY);
        assert_eq!(response.0.metadata, Some(b"Metadata".to_vec()));
        manager.delete(&format!("{}:{}", GET, url)).await?;
        let data = manager.get(&format!("{}:{}", GET, url)).await?;
        assert!(data.is_none());

        // Note: FoyerManager doesn't have a clear() method like cacache/moka
        // since foyer handles eviction internally
        Ok(())
    }

    #[tokio::test]
    async fn foyer_corrupt_data_returns_none() -> Result<()> {
        // Build the cache directly so we can insert corrupt data
        let cache: foyer::HybridCache<String, Vec<u8>> =
            foyer::HybridCacheBuilder::new()
                .memory(100)
                .storage()
                .build()
                .await
                .unwrap();
        let key = "GET:http://example.com/corrupt";

        // Write corrupt data directly to the cache
        cache.insert(key.to_string(), b"not valid serialized data".to_vec());

        // Wrap in FoyerManager
        let manager = FoyerManager::new(cache);

        // get() should return Ok(None) instead of an error
        let result = manager.get(key).await?;
        assert!(result.is_none());
        Ok(())
    }
}

#[cfg(feature = "manager-cacache")]
mod interface_tests {
    use crate::{
        CACacheManager, CacheMode, HttpCache, HttpCacheInterface,
        HttpCacheOptions, url_parse,
    };
    use http::{Request, Response, StatusCode};
    use std::{
        sync::Arc,
        time::{Duration, SystemTime},
    };

    #[tokio::test]
    async fn test_http_cache_interface_analyze_request() {
        let cache_dir = tempfile::tempdir().unwrap();
        let manager = CACacheManager::new(cache_dir.path().to_path_buf(), true);
        let cache = HttpCache {
            mode: CacheMode::Default,
            manager,
            options: HttpCacheOptions::default(),
        };

        // Test GET request (should be cacheable)
        let req = Request::builder()
            .method("GET")
            .uri("https://example.com/test")
            .body(())
            .unwrap();
        let (parts, _) = req.into_parts();

        let analysis = cache.analyze_request(&parts, None).unwrap();
        assert!(analysis.should_cache);
        assert!(!analysis.cache_key.is_empty());
        assert_eq!(analysis.cache_mode, CacheMode::Default);

        // Test POST request (should not be cacheable by default)
        let req = Request::builder()
            .method("POST")
            .uri("https://example.com/test")
            .body(())
            .unwrap();
        let (parts, _) = req.into_parts();

        let analysis = cache.analyze_request(&parts, None).unwrap();
        assert!(!analysis.should_cache);

        // Temporary directory will be automatically cleaned up when dropped
    }

    #[tokio::test]
    async fn test_http_cache_interface_lookup_and_process() {
        let cache_dir = tempfile::tempdir().unwrap();
        let manager = CACacheManager::new(cache_dir.path().to_path_buf(), true);
        let cache = HttpCache {
            mode: CacheMode::Default,
            manager,
            options: HttpCacheOptions::default(),
        };

        // Test cache miss
        let result =
            cache.lookup_cached_response("nonexistent_key").await.unwrap();
        assert!(result.is_none());

        // Create a response to cache
        let response = Response::builder()
            .status(StatusCode::OK)
            .header("cache-control", "max-age=3600")
            .header("content-type", "text/plain")
            .body(b"Hello, world!".to_vec())
            .unwrap();

        // Analyze a request for this response
        let req = Request::builder()
            .method("GET")
            .uri("https://example.com/test")
            .body(())
            .unwrap();
        let (parts, _) = req.into_parts();
        let analysis = cache.analyze_request(&parts, None).unwrap();

        // Process the response (should cache it)
        let processed = cache
            .process_response(
                analysis.clone(),
                response,
                Some(b"Metadata".to_vec()),
            )
            .await
            .unwrap();
        assert_eq!(processed.status(), StatusCode::OK);

        // Try to look up the cached response
        let cached =
            cache.lookup_cached_response(&analysis.cache_key).await.unwrap();
        assert!(cached.is_some());

        let (cached_response, _policy) = cached.unwrap();
        assert_eq!(cached_response.status, StatusCode::OK);
        assert_eq!(cached_response.body, b"Hello, world!");
        assert_eq!(cached_response.metadata, Some(b"Metadata".to_vec()));

        // Temporary directory will be automatically cleaned up when dropped
    }

    #[tokio::test]
    async fn test_http_cache_interface_max_ttl() {
        let cache_dir = tempfile::tempdir().unwrap();
        let manager = CACacheManager::new(cache_dir.path().to_path_buf(), true);
        let cache = HttpCache {
            mode: CacheMode::Default,
            manager,
            options: HttpCacheOptions {
                max_ttl: Some(Duration::ZERO),
                ..HttpCacheOptions::default()
            },
        };

        let response = Response::builder()
            .status(StatusCode::OK)
            .header("cache-control", "max-age=3600")
            .body(b"Hello, world!".to_vec())
            .unwrap();

        let req = Request::builder()
            .method("GET")
            .uri("https://example.com/test")
            .body(())
            .unwrap();
        let (parts, _) = req.into_parts();
        let analysis = cache.analyze_request(&parts, None).unwrap();

        let processed = cache
            .process_response(analysis.clone(), response, None)
            .await
            .unwrap();
        assert_eq!(
            processed.headers().get("cache-control").unwrap(),
            "max-age=3600"
        );

        let cached =
            cache.lookup_cached_response(&analysis.cache_key).await.unwrap();
        let (cached_response, policy) = cached.unwrap();
        assert_eq!(
            cached_response.headers.get("cache-control").map(String::as_str),
            Some("max-age=3600")
        );
        assert_eq!(policy.time_to_live(SystemTime::now()), Duration::ZERO);
        assert!(policy.is_stale(SystemTime::now()));
    }

    #[tokio::test]
    async fn test_http_cache_interface_conditional_requests() {
        let cache_dir = tempfile::tempdir().unwrap();
        let manager = CACacheManager::new(cache_dir.path().to_path_buf(), true);
        let cache = HttpCache {
            mode: CacheMode::Default,
            manager,
            options: HttpCacheOptions::default(),
        };

        // Create and cache a response with an ETag
        let response = Response::builder()
            .status(StatusCode::OK)
            .header("cache-control", "max-age=3600")
            .header("etag", "\"123456\"")
            .body(b"Hello, world!".to_vec())
            .unwrap();

        let req = Request::builder()
            .method("GET")
            .uri("https://example.com/test")
            .body(())
            .unwrap();
        let (parts, _) = req.into_parts();
        let analysis = cache.analyze_request(&parts, None).unwrap();

        // Cache the response
        let _processed = cache
            .process_response(
                analysis.clone(),
                response,
                Some(b"Metadata".to_vec()),
            )
            .await
            .unwrap();

        // Look up the cached response
        let cached =
            cache.lookup_cached_response(&analysis.cache_key).await.unwrap();
        assert!(cached.is_some());

        let (cached_response, policy) = cached.unwrap();

        // Test preparing conditional request
        let mut request_parts = parts.clone();
        let result = cache.prepare_conditional_request(
            &mut request_parts,
            &cached_response,
            &policy,
        );
        assert!(result.is_ok());

        // Check if conditional headers were added (implementation dependent)
        // This tests that the method doesn't panic and returns Ok

        // Temporary directory will be automatically cleaned up when dropped
    }

    #[tokio::test]
    async fn test_http_cache_interface_not_modified() {
        let cache_dir = tempfile::tempdir().unwrap();
        let manager = CACacheManager::new(cache_dir.path().to_path_buf(), true);
        let cache = HttpCache {
            mode: CacheMode::Default,
            manager,
            options: HttpCacheOptions::default(),
        };

        // Create a cached response
        let cached_response = crate::HttpResponse {
            body: b"Cached content".to_vec(),
            headers: crate::HttpHeaders::new(),
            status: 200,
            url: url_parse("https://example.com/test").unwrap(),
            version: crate::HttpVersion::Http11,
            metadata: Some(b"Metadata".to_vec()),
        };

        // Create fresh response parts (simulating 304 Not Modified)
        let fresh_response = Response::builder()
            .status(StatusCode::NOT_MODIFIED)
            .header("last-modified", "Wed, 21 Oct 2015 07:28:00 GMT")
            .body(())
            .unwrap();
        let (fresh_parts, _) = fresh_response.into_parts();

        // Test handling not modified
        let result = cache
            .handle_not_modified(cached_response.clone(), &fresh_parts)
            .await;
        assert!(result.is_ok());

        let updated_response = result.unwrap();
        assert_eq!(updated_response.body, b"Cached content");
        assert_eq!(updated_response.status, 200);
        assert_eq!(updated_response.metadata, Some(b"Metadata".to_vec()));

        // Temporary directory will be automatically cleaned up when dropped
    }

    #[tokio::test]
    async fn test_http_cache_interface_cache_bust() {
        let cache_dir = tempfile::tempdir().unwrap();
        let manager = CACacheManager::new(cache_dir.path().to_path_buf(), true);
        let options = HttpCacheOptions {
            cache_bust: Some(Arc::new(
                |req: &http::request::Parts,
                 _key: &Option<crate::CacheKey>,
                 _url: &str| {
                    // Bust cache for DELETE requests
                    if req.method == http::Method::DELETE {
                        vec!["GET:https://example.com/test".to_string()]
                    } else {
                        vec![]
                    }
                },
            )),
            ..HttpCacheOptions::default()
        };

        let cache = HttpCache { mode: CacheMode::Default, manager, options };

        // Test that cache bust keys are included in analysis
        let req = Request::builder()
            .method("DELETE")
            .uri("https://example.com/test")
            .body(())
            .unwrap();
        let (parts, _) = req.into_parts();

        let analysis = cache.analyze_request(&parts, None).unwrap();
        assert!(!analysis.cache_bust_keys.is_empty());
        assert_eq!(analysis.cache_bust_keys[0], "GET:https://example.com/test");

        // Temporary directory will be automatically cleaned up when dropped
    }

    #[tokio::test]
    async fn test_cache_mode_override_precedence() {
        let cache_dir = tempfile::tempdir().unwrap();
        let manager = CACacheManager::new(cache_dir.path().to_path_buf(), true);

        // Test cache_mode_fn is used when no override
        let options = HttpCacheOptions {
            cache_mode_fn: Some(Arc::new(|_| CacheMode::NoStore)),
            ..HttpCacheOptions::default()
        };
        let cache = HttpCache {
            mode: CacheMode::Default,
            manager: manager.clone(),
            options,
        };

        let req = Request::builder()
            .method("GET")
            .uri("https://example.com/test")
            .body(())
            .unwrap();
        let (parts, _) = req.into_parts();

        // Without override, should use cache_mode_fn (NoStore)
        let analysis = cache.analyze_request(&parts, None).unwrap();
        assert_eq!(analysis.cache_mode, CacheMode::NoStore);
        assert!(!analysis.should_cache); // NoStore means not cacheable

        // With override, should use override instead of cache_mode_fn
        let analysis =
            cache.analyze_request(&parts, Some(CacheMode::ForceCache)).unwrap();
        assert_eq!(analysis.cache_mode, CacheMode::ForceCache);
        assert!(analysis.should_cache); // ForceCache overrides NoStore
    }

    #[tokio::test]
    async fn test_custom_cache_key_generation() {
        let cache_dir = tempfile::tempdir().unwrap();
        let manager = CACacheManager::new(cache_dir.path().to_path_buf(), true);

        // Test with custom cache key generator
        let options = HttpCacheOptions {
            cache_key: Some(Arc::new(|req: &http::request::Parts| {
                format!("custom:{}:{}", req.method, req.uri)
            })),
            ..HttpCacheOptions::default()
        };
        let cache = HttpCache { mode: CacheMode::Default, manager, options };

        let req = Request::builder()
            .method("GET")
            .uri("https://example.com/test")
            .body(())
            .unwrap();
        let (parts, _) = req.into_parts();

        let analysis = cache.analyze_request(&parts, None).unwrap();
        assert_eq!(analysis.cache_key, "custom:GET:https://example.com/test");
    }

    #[tokio::test]
    async fn test_cache_status_headers_disabled() {
        let cache_dir = tempfile::tempdir().unwrap();
        let manager = CACacheManager::new(cache_dir.path().to_path_buf(), true);

        // Test with cache status headers disabled
        let options = HttpCacheOptions {
            cache_status_headers: false,
            ..HttpCacheOptions::default()
        };
        let cache = HttpCache { mode: CacheMode::Default, manager, options };

        // Create a cached response
        let cached_response = crate::HttpResponse {
            body: b"Cached content".to_vec(),
            headers: crate::HttpHeaders::new(),
            status: 200,
            url: url_parse("https://example.com/test").unwrap(),
            version: crate::HttpVersion::Http11,
            metadata: Some(b"Metadata".to_vec()),
        };

        // Create fresh response parts
        let fresh_response = Response::builder()
            .status(StatusCode::NOT_MODIFIED)
            .header("last-modified", "Wed, 21 Oct 2015 07:28:00 GMT")
            .body(())
            .unwrap();
        let (fresh_parts, _) = fresh_response.into_parts();

        // Test handling not modified with headers disabled
        let result = cache
            .handle_not_modified(cached_response.clone(), &fresh_parts)
            .await
            .unwrap();

        // Should not have cache status headers
        assert!(!result.headers.contains_key(crate::XCACHE));
        assert!(!result.headers.contains_key(crate::XCACHELOOKUP));
    }

    #[tokio::test]
    async fn test_process_response_non_cacheable() {
        let cache_dir = tempfile::tempdir().unwrap();
        let manager = CACacheManager::new(cache_dir.path().to_path_buf(), true);
        let cache = HttpCache {
            mode: CacheMode::Default,
            manager,
            options: HttpCacheOptions::default(),
        };

        // Create a POST request (not cacheable)
        let req = Request::builder()
            .method("POST")
            .uri("https://example.com/test")
            .body(())
            .unwrap();
        let (parts, _) = req.into_parts();
        let analysis = cache.analyze_request(&parts, None).unwrap();
        assert!(!analysis.should_cache);

        // Create a response
        let response = Response::builder()
            .status(StatusCode::OK)
            .header("content-type", "text/plain")
            .body(b"Hello, world!".to_vec())
            .unwrap();

        // Process the response (should NOT cache it)
        let processed = cache
            .process_response(analysis.clone(), response, None)
            .await
            .unwrap();
        assert_eq!(processed.status(), StatusCode::OK);
        assert_eq!(processed.body(), b"Hello, world!");

        // Verify it wasn't cached
        let cached =
            cache.lookup_cached_response(&analysis.cache_key).await.unwrap();
        assert!(cached.is_none());
    }

    #[tokio::test]
    async fn test_cache_analysis_fields() {
        let cache_dir = tempfile::tempdir().unwrap();
        let manager = CACacheManager::new(cache_dir.path().to_path_buf(), true);
        let cache = HttpCache {
            mode: CacheMode::ForceCache,
            manager,
            options: HttpCacheOptions::default(),
        };

        let req = Request::builder()
            .method("GET")
            .uri("https://example.com/test?param=value")
            .header("user-agent", "test-agent")
            .body(())
            .unwrap();
        let (parts, _) = req.into_parts();

        let analysis =
            cache.analyze_request(&parts, Some(CacheMode::NoCache)).unwrap();

        // Test all fields are properly populated
        assert!(!analysis.cache_key.is_empty());
        assert!(analysis.cache_key.contains("GET"));
        assert!(analysis.cache_key.contains("https://example.com/test"));
        assert!(analysis.should_cache); // GET with NoCache mode should be cacheable
        assert_eq!(analysis.cache_mode, CacheMode::NoCache); // Override should take precedence
        assert!(analysis.cache_bust_keys.is_empty()); // No cache bust configured

        // Test request_parts are properly cloned
        assert_eq!(analysis.request_parts.method, "GET");
        assert_eq!(
            analysis.request_parts.uri.to_string(),
            "https://example.com/test?param=value"
        );
        assert!(analysis.request_parts.headers.contains_key("user-agent"));
    }
}

#[cfg(feature = "manager-cacache")]
mod metadata_provider_tests {
    use crate::{
        CACacheManager, CacheMode, HttpCache, HttpCacheInterface,
        HttpCacheOptions,
    };
    use http::{Request, Response, StatusCode};
    use std::sync::Arc;

    #[tokio::test]
    async fn test_metadata_provider_generates_metadata() {
        let cache_dir = tempfile::tempdir().unwrap();
        let manager = CACacheManager::new(cache_dir.path().to_path_buf(), true);

        // Configure cache with a metadata provider
        let options = HttpCacheOptions {
            metadata_provider: Some(Arc::new(
                |request_parts, response_parts| {
                    // Generate metadata based on request path and response status
                    let metadata = format!(
                        "path={};status={}",
                        request_parts.uri.path(),
                        response_parts.status.as_u16()
                    );
                    Some(metadata.into_bytes())
                },
            )),
            ..Default::default()
        };

        let cache = HttpCache { mode: CacheMode::Default, manager, options };

        // Create a GET request
        let request = Request::builder()
            .method("GET")
            .uri("https://example.com/api/data")
            .body(())
            .unwrap();
        let (request_parts, _) = request.into_parts();

        let analysis = cache.analyze_request(&request_parts, None).unwrap();

        // Create a cacheable response
        let response = Response::builder()
            .status(StatusCode::OK)
            .header("cache-control", "max-age=3600")
            .body(b"response body".to_vec())
            .unwrap();

        // Process the response (should generate and store metadata)
        let _ = cache
            .process_response(analysis.clone(), response, None)
            .await
            .unwrap();

        // Look up the cached response
        let cached =
            cache.lookup_cached_response(&analysis.cache_key).await.unwrap();
        assert!(cached.is_some());

        let (cached_response, _policy) = cached.unwrap();

        // Verify metadata was generated and stored
        assert!(cached_response.metadata.is_some());
        let metadata = cached_response.metadata.unwrap();
        let metadata_str = String::from_utf8(metadata).unwrap();
        assert_eq!(metadata_str, "path=/api/data;status=200");
    }

    #[tokio::test]
    async fn test_metadata_provider_returns_none() {
        let cache_dir = tempfile::tempdir().unwrap();
        let manager = CACacheManager::new(cache_dir.path().to_path_buf(), true);

        // Configure cache with a metadata provider that returns None
        let options = HttpCacheOptions {
            metadata_provider: Some(Arc::new(
                |_request_parts, _response_parts| {
                    None // Don't generate metadata for this response
                },
            )),
            ..Default::default()
        };

        let cache = HttpCache { mode: CacheMode::Default, manager, options };

        // Create a GET request
        let request = Request::builder()
            .method("GET")
            .uri("https://example.com/test")
            .body(())
            .unwrap();
        let (request_parts, _) = request.into_parts();

        let analysis = cache.analyze_request(&request_parts, None).unwrap();

        // Create a cacheable response
        let response = Response::builder()
            .status(StatusCode::OK)
            .header("cache-control", "max-age=3600")
            .body(b"response body".to_vec())
            .unwrap();

        // Process the response
        let _ = cache
            .process_response(analysis.clone(), response, None)
            .await
            .unwrap();

        // Look up the cached response
        let cached =
            cache.lookup_cached_response(&analysis.cache_key).await.unwrap();
        assert!(cached.is_some());

        let (cached_response, _policy) = cached.unwrap();

        // Verify metadata is None
        assert!(cached_response.metadata.is_none());
    }

    #[tokio::test]
    async fn test_explicit_metadata_overrides_provider() {
        let cache_dir = tempfile::tempdir().unwrap();
        let manager = CACacheManager::new(cache_dir.path().to_path_buf(), true);

        // Configure cache with a metadata provider
        let options = HttpCacheOptions {
            metadata_provider: Some(Arc::new(
                |_request_parts, _response_parts| {
                    Some(b"from-provider".to_vec())
                },
            )),
            ..Default::default()
        };

        let cache = HttpCache { mode: CacheMode::Default, manager, options };

        // Create a GET request
        let request = Request::builder()
            .method("GET")
            .uri("https://example.com/test")
            .body(())
            .unwrap();
        let (request_parts, _) = request.into_parts();

        let analysis = cache.analyze_request(&request_parts, None).unwrap();

        // Create a cacheable response
        let response = Response::builder()
            .status(StatusCode::OK)
            .header("cache-control", "max-age=3600")
            .body(b"response body".to_vec())
            .unwrap();

        // Process the response with explicit metadata (should override provider)
        let _ = cache
            .process_response(
                analysis.clone(),
                response,
                Some(b"explicit-metadata".to_vec()),
            )
            .await
            .unwrap();

        // Look up the cached response
        let cached =
            cache.lookup_cached_response(&analysis.cache_key).await.unwrap();
        assert!(cached.is_some());

        let (cached_response, _policy) = cached.unwrap();

        // Verify explicit metadata takes precedence over provider
        assert!(cached_response.metadata.is_some());
        let metadata = cached_response.metadata.unwrap();
        assert_eq!(metadata, b"explicit-metadata");
    }

    #[tokio::test]
    async fn test_metadata_provider_with_conditional_logic() {
        let cache_dir = tempfile::tempdir().unwrap();
        let manager = CACacheManager::new(cache_dir.path().to_path_buf(), true);

        // Configure cache with a metadata provider that only generates metadata for certain paths
        let options = HttpCacheOptions {
            metadata_provider: Some(Arc::new(
                |request_parts, response_parts| {
                    // Only generate metadata for API paths
                    if request_parts.uri.path().starts_with("/api/") {
                        let content_type = response_parts
                            .headers
                            .get("content-type")
                            .and_then(|v| v.to_str().ok())
                            .unwrap_or("unknown");
                        Some(
                            format!("content-type={}", content_type)
                                .into_bytes(),
                        )
                    } else {
                        None
                    }
                },
            )),
            ..Default::default()
        };

        let cache = HttpCache { mode: CacheMode::Default, manager, options };

        // Test 1: API path should generate metadata
        let api_request = Request::builder()
            .method("GET")
            .uri("https://example.com/api/users")
            .body(())
            .unwrap();
        let (api_parts, _) = api_request.into_parts();

        let api_analysis = cache.analyze_request(&api_parts, None).unwrap();

        let api_response = Response::builder()
            .status(StatusCode::OK)
            .header("cache-control", "max-age=3600")
            .header("content-type", "application/json")
            .body(b"[]".to_vec())
            .unwrap();

        let _ = cache
            .process_response(api_analysis.clone(), api_response, None)
            .await
            .unwrap();

        let cached = cache
            .lookup_cached_response(&api_analysis.cache_key)
            .await
            .unwrap();
        let (cached_response, _) = cached.unwrap();
        assert!(cached_response.metadata.is_some());
        let metadata_str =
            String::from_utf8(cached_response.metadata.unwrap()).unwrap();
        assert_eq!(metadata_str, "content-type=application/json");

        // Test 2: Non-API path should not generate metadata
        let static_request = Request::builder()
            .method("GET")
            .uri("https://example.com/static/style.css")
            .body(())
            .unwrap();
        let (static_parts, _) = static_request.into_parts();

        let static_analysis =
            cache.analyze_request(&static_parts, None).unwrap();

        let static_response = Response::builder()
            .status(StatusCode::OK)
            .header("cache-control", "max-age=3600")
            .header("content-type", "text/css")
            .body(b"body {}".to_vec())
            .unwrap();

        let _ = cache
            .process_response(static_analysis.clone(), static_response, None)
            .await
            .unwrap();

        let cached = cache
            .lookup_cached_response(&static_analysis.cache_key)
            .await
            .unwrap();
        let (cached_response, _) = cached.unwrap();
        assert!(cached_response.metadata.is_none());
    }
}

#[cfg(all(test, feature = "rate-limiting"))]
mod rate_limiting_tests {
    use super::*;
    use crate::HttpCacheOptions;
    use crate::rate_limiting::{
        CacheAwareRateLimiter, DirectRateLimiter, DomainRateLimiter, Quota,
    };
    use crate::url_hostname;
    use std::num::NonZero;
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};

    // Mock rate limiter that tracks calls for testing
    #[derive(Debug)]
    struct MockRateLimiter {
        calls: Arc<Mutex<Vec<String>>>,
        delay: Duration,
    }

    impl MockRateLimiter {
        fn new(delay: Duration) -> Self {
            Self { calls: Arc::new(Mutex::new(Vec::new())), delay }
        }
    }

    impl CacheAwareRateLimiter for MockRateLimiter {
        fn until_key_ready(
            &self,
            key: &str,
        ) -> std::pin::Pin<Box<dyn Future<Output = ()> + Send + '_>> {
            let key = key.to_string();
            Box::pin(async move {
                self.calls.lock().unwrap().push(key);
                if !self.delay.is_zero() {
                    tokio::time::sleep(self.delay).await;
                }
            })
        }

        fn check_key(&self, _key: &str) -> bool {
            true
        }
    }

    #[test]
    fn test_domain_rate_limiter_creation() {
        let quota = Quota::per_second(NonZero::new(1).unwrap());
        let limiter = DomainRateLimiter::new(quota);

        // Test that we can check keys without panicking
        assert!(limiter.check_key("example.com"));
        assert!(limiter.check_key("another.com"));
    }

    #[test]
    fn test_direct_rate_limiter_creation() {
        let quota = Quota::per_second(NonZero::new(10).unwrap()); // Higher quota for testing
        let limiter = DirectRateLimiter::direct(quota);

        // Test that we can check keys (key is ignored for direct limiter)
        // Use the same key since it's a direct limiter
        assert!(limiter.check_key("any_key"));
    }

    #[tokio::test]
    async fn test_rate_limiting_options_integration() {
        // Test that HttpCacheOptions properly stores and uses rate limiter
        let rate_limiter = MockRateLimiter::new(Duration::from_millis(1));
        let call_counter = rate_limiter.calls.clone();

        let options = HttpCacheOptions {
            rate_limiter: Some(Arc::new(rate_limiter)),
            ..Default::default()
        };

        // Verify rate limiter is stored
        assert!(options.rate_limiter.is_some());

        // Simulate rate limiting call
        if let Some(limiter) = &options.rate_limiter {
            limiter.until_key_ready("test-domain").await;
        }

        // Verify the call was recorded
        assert_eq!(call_counter.lock().unwrap().len(), 1);
        assert_eq!(call_counter.lock().unwrap()[0], "test-domain");
    }

    #[tokio::test]
    async fn test_rate_limiting_with_actual_governor() {
        // Test with actual governor rate limiter
        let quota = Quota::per_second(NonZero::new(2).unwrap()); // 2 requests per second
        let limiter = DomainRateLimiter::new(quota);

        let start = Instant::now();

        // First request should be immediate
        limiter.until_key_ready("example.com").await;
        let first_duration = start.elapsed();

        // Second request should also be immediate (within burst)
        limiter.until_key_ready("example.com").await;
        let second_duration = start.elapsed();

        // Both should be very fast
        assert!(first_duration < Duration::from_millis(10));
        assert!(second_duration < Duration::from_millis(10));

        // Test with different domain (should be separate rate limit)
        limiter.until_key_ready("other.com").await;
        let third_duration = start.elapsed();
        assert!(third_duration < Duration::from_millis(10));
    }

    #[tokio::test]
    async fn test_direct_rate_limiter_behavior() {
        // Test direct rate limiter that applies globally
        let quota = Quota::per_second(NonZero::new(10).unwrap()); // Higher quota for testing
        let limiter = DirectRateLimiter::direct(quota);

        let start = Instant::now();

        // First request should be immediate
        limiter.until_key_ready("any_key").await;
        let first_duration = start.elapsed();
        assert!(first_duration < Duration::from_millis(100));

        // Test that check_key works (should still have quota)
        assert!(limiter.check_key("any_key"));
    }

    #[test]
    fn test_http_cache_options_debug_with_rate_limiting() {
        let quota = Quota::per_second(NonZero::new(1).unwrap());
        let rate_limiter = DomainRateLimiter::new(quota);

        let options = HttpCacheOptions {
            rate_limiter: Some(Arc::new(rate_limiter)),
            ..Default::default()
        };

        let debug_string = format!("{:?}", options);

        // Verify debug output includes rate limiter field
        assert!(debug_string.contains("rate_limiter"));
        assert!(debug_string.contains("Option<CacheAwareRateLimiter>"));
    }

    #[test]
    fn test_http_cache_options_default_no_rate_limiting() {
        let options = HttpCacheOptions::default();

        // Verify default has no rate limiter
        assert!(options.rate_limiter.is_none());
    }

    // Integration test that would require more complex setup
    // This tests the flow conceptually but would need a full middleware setup
    #[tokio::test]
    async fn test_rate_limiter_key_extraction() {
        let url = url_parse("https://api.example.com/users").unwrap();
        let host = url_hostname(&url).unwrap_or("unknown");

        assert_eq!(host, "api.example.com");

        // Test with different URLs
        let url2 = url_parse("https://other-api.example.com/posts").unwrap();
        let host2 = url_hostname(&url2).unwrap_or("unknown");

        assert_eq!(host2, "other-api.example.com");

        // Test with localhost
        let url3 = url_parse("http://localhost:8080/test").unwrap();
        let host3 = url_hostname(&url3).unwrap_or("unknown");

        assert_eq!(host3, "localhost");
    }
}

mod ttl_tests {
    use crate::{CacheOptions, HttpCacheOptions};
    use http::{Request, Response};
    use std::time::{Duration, SystemTime};

    const MIN: Duration = Duration::from_secs(60);
    const HOUR: Duration = Duration::from_secs(60 * 60);
    const DAY: Duration = Duration::from_secs(24 * 60 * 60);

    fn http_date(offset_from_now: Duration, future: bool) -> String {
        let now = SystemTime::now();
        httpdate::fmt_http_date(if future {
            now + offset_from_now
        } else {
            now - offset_from_now
        })
    }

    /// The time-to-live of a freshly received response with `headers`.
    fn ttl(options: &HttpCacheOptions, headers: &[(&str, &str)]) -> Duration {
        let (req, _) =
            Request::get("https://example.com/").body(()).unwrap().into_parts();
        let mut res = Response::builder();
        for (name, value) in headers {
            res = res.header(*name, *value);
        }
        let (res, _) = res.body(()).unwrap().into_parts();
        options.create_cache_policy(&req, &res).time_to_live(SystemTime::now())
    }

    /// Asserts `actual` is `expected`, allowing for time passing in the test.
    #[track_caller]
    fn assert_ttl(actual: Duration, expected: Duration) {
        assert!(
            actual <= expected && actual + Duration::from_secs(5) > expected,
            "expected a ttl of {expected:?}, got {actual:?}"
        );
    }

    fn options(
        default_ttl: Option<Duration>,
        max_ttl: Option<Duration>,
    ) -> HttpCacheOptions {
        HttpCacheOptions { default_ttl, max_ttl, ..Default::default() }
    }

    #[test]
    fn no_expiration_is_stale_without_default_ttl() {
        assert_ttl(ttl(&options(None, None), &[]), Duration::ZERO);
        assert_ttl(ttl(&options(None, Some(HOUR)), &[]), Duration::ZERO);
    }

    #[test]
    fn default_ttl_applies_without_expiration() {
        assert_ttl(ttl(&options(Some(MIN), None), &[]), MIN);
        assert_ttl(ttl(&options(Some(MIN), Some(HOUR)), &[]), MIN);
        let headers = [("cache-control", "public")];
        assert_ttl(ttl(&options(Some(MIN), None), &headers), MIN);
    }

    #[test]
    fn max_ttl_caps_default_ttl() {
        assert_ttl(ttl(&options(Some(DAY), Some(HOUR)), &[]), HOUR);
    }

    #[test]
    fn max_age_takes_precedence_over_default_ttl() {
        let headers = [("cache-control", "max-age=3600")];
        assert_ttl(ttl(&options(Some(MIN), None), &headers), HOUR);
        let headers = [("cache-control", "max-age=0")];
        assert_ttl(ttl(&options(Some(MIN), None), &headers), Duration::ZERO);
    }

    #[test]
    fn max_ttl_caps_max_age() {
        let headers = [("cache-control", "max-age=86400")];
        assert_ttl(ttl(&options(None, Some(HOUR)), &headers), HOUR);
        let headers = [("cache-control", "max-age=60")];
        assert_ttl(ttl(&options(None, Some(HOUR)), &headers), MIN);
    }

    #[test]
    fn max_ttl_keeps_no_store_from_another_header() {
        let headers =
            [("cache-control", "max-age=60"), ("cache-control", "no-store")];
        assert_ttl(ttl(&options(None, Some(HOUR)), &headers), Duration::ZERO);
    }

    #[test]
    fn max_ttl_counts_from_age() {
        let headers = [("cache-control", "max-age=86400"), ("age", "600")];
        assert_ttl(ttl(&options(None, Some(HOUR)), &headers), HOUR - 10 * MIN);
    }

    #[test]
    fn expires_takes_precedence_over_default_ttl() {
        let expires = http_date(HOUR, true);
        let headers = [("expires", expires.as_str())];
        assert_ttl(ttl(&options(Some(MIN), None), &headers), HOUR);
    }

    #[test]
    fn max_ttl_keeps_shorter_expires() {
        let expires = http_date(10 * MIN, true);
        let headers = [("expires", expires.as_str())];
        assert_ttl(ttl(&options(Some(MIN), Some(HOUR)), &headers), 10 * MIN);
    }

    #[test]
    fn max_ttl_caps_expires() {
        let expires = http_date(DAY, true);
        let headers = [("expires", expires.as_str())];
        assert_ttl(ttl(&options(None, Some(HOUR)), &headers), HOUR);
    }

    #[test]
    fn past_or_invalid_expires_is_stale_despite_default_ttl() {
        let expires = http_date(HOUR, false);
        for expires in [expires.as_str(), "0"] {
            let headers = [("expires", expires)];
            assert_ttl(
                ttl(&options(Some(MIN), None), &headers),
                Duration::ZERO,
            );
        }
    }

    #[test]
    fn default_ttl_replaces_heuristic() {
        let last_modified = http_date(10 * DAY, false);
        let headers = [("last-modified", last_modified.as_str())];
        // 10% of the time since it was last modified
        assert_ttl(ttl(&options(None, None), &headers), DAY);
        assert_ttl(ttl(&options(None, Some(HOUR)), &headers), HOUR);
        assert_ttl(ttl(&options(Some(MIN), None), &headers), MIN);
    }

    #[test]
    fn default_ttl_does_not_override_no_cache_or_no_store() {
        for cache_control in ["no-cache", "no-store"] {
            let headers = [("cache-control", cache_control)];
            assert_ttl(
                ttl(&options(Some(MIN), None), &headers),
                Duration::ZERO,
            );
        }
        let headers = [("pragma", "no-cache")];
        assert_ttl(ttl(&options(Some(MIN), None), &headers), Duration::ZERO);
    }

    #[test]
    fn shared_cache_uses_s_maxage() {
        let shared = |default_ttl, max_ttl| HttpCacheOptions {
            cache_options: Some(CacheOptions {
                shared: true,
                ..Default::default()
            }),
            ..options(default_ttl, max_ttl)
        };
        let headers = [("cache-control", "s-maxage=600")];
        assert_ttl(ttl(&shared(Some(MIN), None), &headers), 10 * MIN);
        assert_ttl(ttl(&shared(None, Some(MIN)), &headers), MIN);
    }

    #[test]
    fn private_cache_ignores_s_maxage() {
        let private = |default_ttl, max_ttl| HttpCacheOptions {
            cache_options: Some(CacheOptions {
                shared: false,
                ..Default::default()
            }),
            ..options(default_ttl, max_ttl)
        };
        let headers = [("cache-control", "s-maxage=600")];
        assert_ttl(ttl(&private(Some(MIN), None), &headers), MIN);
        assert_ttl(ttl(&private(None, None), &headers), Duration::ZERO);
    }

    #[test]
    fn directives_are_read_across_headers() {
        let headers =
            [("cache-control", "public"), ("cache-control", "max-age=86400")];
        assert_ttl(ttl(&options(Some(MIN), Some(HOUR)), &headers), HOUR);
    }
}

/// The values of the header `name` in `headers`.
fn header_values<'a>(headers: &'a http::HeaderMap, name: &str) -> Vec<&'a str> {
    headers.get_all(name).iter().map(|v| v.to_str().unwrap()).collect()
}

#[test]
fn restore_repeated_headers_after_before_request() -> Result<()> {
    use http_cache_semantics::{BeforeRequest, CachePolicy};
    use std::time::SystemTime;

    let req = http::Request::get("http://example.com/")
        .header("x-test", "a")
        .header("x-test", "b")
        .body(())?;
    for (cache_control, fresh) in [("max-age=3600", true), ("no-cache", false)]
    {
        let res = http::Response::builder()
            .header(CACHE_CONTROL, cache_control)
            .header("etag", "\"v1\"")
            .header("x-multi", "a")
            .header("x-multi", "b")
            .body(())?;
        let policy = CachePolicy::new(&req, &res);
        match policy.before_request(&req, SystemTime::now()) {
            BeforeRequest::Fresh(mut parts) => {
                assert!(fresh);
                crate::restore_repeated_headers(
                    &mut parts.headers,
                    res.headers(),
                );
                assert_eq!(
                    header_values(&parts.headers, "x-multi"),
                    ["a", "b"]
                );
                assert_eq!(header_values(&parts.headers, "age"), ["0"]);
            }
            BeforeRequest::Stale { request: mut parts, .. } => {
                assert!(!fresh);
                crate::restore_repeated_headers(
                    &mut parts.headers,
                    req.headers(),
                );
                assert_eq!(header_values(&parts.headers, "x-test"), ["a", "b"]);
                assert_eq!(
                    header_values(&parts.headers, "if-none-match"),
                    ["\"v1\""]
                );
            }
        }
    }
    Ok(())
}

#[test]
fn allows_stale_on_error_directives() -> Result<()> {
    let cases = [
        ("public, max-age=0", true, true),
        ("Must-Revalidate", true, false),
        ("no-cache", true, false),
        ("no-cache=\"set-cookie\"", true, false),
        ("proxy-revalidate", true, false),
        ("proxy-revalidate", false, true),
        ("s-maxage=0", true, false),
        ("s-maxage=0", false, true),
    ];
    for (cache_control, shared, allowed) in cases {
        let mut headers = http::HeaderMap::new();
        headers.insert(CACHE_CONTROL, cache_control.parse()?);
        assert_eq!(
            crate::allows_stale_on_error(&headers, shared),
            allowed,
            "with {cache_control:?}, shared {shared}"
        );
    }
    Ok(())
}
