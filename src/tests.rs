//! The server end to end against a stub atlas: the MCP protocol, every tool, the token gate, and the rule that no
//! field atlas does not describe as Den's own ever reaches a model.

use crate::auth::tests::{claims, key, token};
use crate::{handle, unix_now, AppState};
use bytes::Bytes;
use http_body_util::{BodyExt, Full};
use hyper::{Request, StatusCode};
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};

/// What the stub atlas was asked, in order.
type Asked = Arc<Mutex<Vec<String>>>;

/// Canned atlas answers, by path prefix. Every one carries fields a model must never see — TMDB's poster path,
/// genre ids, ratings and ids — so the allowlist is exercised on each.
fn canned(path: &str) -> Option<Value> {
    let card = |kind: &str, id: u64, title: &str, year: u64| {
        json!({ "type": kind, "id": id, "title": title, "posterPath": "/p.jpg", "year": year,
                "genreIds": [80], "primaryGenre": "Crime", "imdbId": "tt1", "originalLanguage": "sv",
                "score": 0.9, "f": { "pop": 0.8 }, "voteAverage": 7.9, "overview": "TMDB text" })
    };
    let mut tmdb_named = card("movie", 42, "Named by TMDB", 2001);
    tmdb_named["titleFrom"] = json!("tmdb");
    Some(if path == "/index/schema.json" {
        // A kind atlas grew after this server shipped: refused because the schema names it TMDB's.
        json!({ "tmdb": { "filterKinds": ["rating", "character", "futuretmdb"] } })
    } else if path.starts_with("/index/query.json?q=heists%20without%20gore") {
        // "without gore" read as something to leave out, matched to nothing Den can leave out.
        json!({
            "parse": { "leftover": "heists", "excluded": { "phrases": ["gore"], "countries": [], "decades": [],
                       "mediaTypes": [], "genres": [], "labels": [], "plotFacets": [], "basedOnKind": [],
                       "people": [], "titles": 0 } },
            "hits": [card("movie", 949, "Heat", 1995)], "total": 480, "ignored": [], "unknownValues": [],
        })
    } else if path.starts_with("/index/query.json") {
        json!({
            "parse": { "mediaType": null, "country": "SE", "decade": 1990, "genres": [53], "labels": ["Slow Burn"],
                       "plotFacets": [], "leftover": "", "excluded": null, "lambda": 0.5 },
            "people": [{ "qid": "Q1", "id": 77, "name": "Ann Actor", "credits": 3 }],
            "hits": [card("movie", 949, "Heat", 1995), card("series", 1396, "Breaking Bad", 2008), tmdb_named],
            "total": 3, "semantics": {}, "coverage": {},
            "ignored": ["country=FI"], "unknownValues": [],
        })
    } else if path.starts_with("/index/filter/all/titles.json?sel=like:movie-949") {
        json!({ "titles": [card("movie", 1, "Insomnia", 1997), card("series", 2, "The Bridge", 2011)],
                "total": 2, "order": "like:movie-949", "coverage": {}, "ignored": [] })
    } else if path.starts_with("/index/filter/all/titles.json?sel=like:movie-550") {
        json!({ "titles": [card("series", 2, "The Bridge", 2011), card("movie", 3, "The Hunt", 2012)],
                "total": 2, "order": "like:movie-550", "coverage": {}, "ignored": [] })
    } else if path.starts_with("/index/filter/") && path.contains("/titles.json") {
        json!({ "titles": [card("movie", 5, "Let the Right One In", 2008)], "total": 31, "order": "x",
                "coverage": { "language": { "count": 27, "denominator": 100 },
                              "rating": { "count": 90, "denominator": 100 } },
                "ignored": [], "unknownValues": ["mood:tense"], "denominator": 47613 })
    } else if path.contains("/values/") && !path.contains("/people/values/") {
        json!({ "kind": "person", "mode": "and", "complete": true,
                "values": [{ "id": "Q25191", "name": "Christopher Nolan", "count": 12, "tmdbId": 525 }] })
    } else if path.contains("/people/counts.json") {
        json!({ "total": 5, "traits": { "gender": {
            "mode": "single", "complete": true,
            "values": { "Q6581097": 3, "Q6581072": 2 },
            "labels": { "Q6581097": "male", "Q6581072": "female" } } } })
    } else if path.contains("/people.json") {
        let born = if path.contains("born:1980") { 1984 } else { 1976 };
        let mut answer = json!({
            "people": [{ "id": format!("Q{born}"), "name": format!("Actor {born}"), "tmdbId": 99, "credits": 4,
                         "roles": ["cast"], "gender": ["Q6581097"], "citizenship": ["Q34"],
                         "born": { "precision": "day", "date": format!("{born}-05-01"), "year": born } }],
            "total": 1, "labels": { "Q6581097": "male", "Q34": "Sweden" },
            "traitCoverage": { "gender": { "count": 98, "denominator": 100 } }, "coverage": {}, "ignored": [],
        });
        if born == 1984 {
            answer["people"][0]["died"] = json!({ "precision": "year", "year": 2024 });
        } else {
            // What they are known for (den-atlas#80): titles from the corpus, planted with a TMDB field.
            answer["people"][0]["knownFor"] = json!([card("movie", 949, "Heat", 1995), { "type": "movie" }]);
        }
        // An atlas that orders by name says so; one that names no order ordered by credits.
        if path.contains("order=name") {
            answer["order"] = json!("name");
        }
        answer
    } else if path.contains("/people/values/citizenship.json?q=iceland") {
        // Atlas's own trait lookup (den-atlas#80), for one question only: any other is a 404, as on an atlas
        // without the route.
        json!({ "kind": "citizenship", "values": [{ "id": "Q189", "name": "Iceland", "count": 4 }],
                "complete": true, "denominator": 100 })
    } else if path.starts_with("/index/filter/") && path.contains("/counts.json") {
        json!({ "total": 40, "denominator": 47613, "kinds": {
            "genre": { "values": { "80": 20, "18": 30 }, "complete": true },
            "rating": { "values": { "7": 10 }, "complete": true },
            "mood": { "values": { "Tense/Edge-of-seat": 10, "Slow-burn": 5 }, "complete": true },
            "region": { "values": { "scandinavian": 5, "nordic": 6 },
                        "labels": { "scandinavian": "Scandinavian", "nordic": "Nordic" }, "complete": true },
            "language": { "values": { "sv": 3, "en": 30 }, "complete": true },
            "person": { "values": { "Q1": 3 }, "labels": { "Q1": "Ann Actor" }, "complete": false } } })
    } else if path == "/index/title/movie/550.json" || path == "/index/title/series/1399.json" {
        let (kind, id, name, year) = if path.contains("movie") {
            ("movie", 550, "Fight Club", 1999)
        } else {
            ("series", 1399, "Game of Thrones", 2011)
        };
        let mut title = card(kind, id, name, year);
        title["indexed"] = json!(true);
        title["posterPath"] = json!("/p.jpg");
        title
    } else if path == "/index/title/movie/949.json" {
        let mut title = card("movie", 949, "Heat", 1995);
        title["indexed"] = json!(true);
        title["labels"] =
            json!({ "primaryGenre": "Crime", "animated": false, "subgenres": ["Heist"], "moods": [] });
        title["plotFacets"] = json!({ "ending": "tragic" });
        title["premiseTags"] = json!(["cop-and-robber-mirror-image"]);
        title["countries"] = json!(["US"]);
        title["makers"] = json!([{ "id": "Q1", "name": "Michael Mann", "tmdbId": 638 }]);
        title["cast"] = json!([{ "id": "Q2", "name": "Al Pacino" }]);
        title["castTotal"] = json!(40);
        // Its awards by ceremony (den-atlas#94), one planted with an id that is no Q-id.
        title["awards"] = json!([{ "id": "Q19020", "name": "Academy Awards", "won": false },
                                 { "id": "Q1011547", "name": "Golden Globe Awards", "won": true },
                                 { "id": "x", "name": "x", "won": true }]);
        title
    } else if path == "/index/studios/movie/949.json" {
        json!({ "studios": [{ "id": "Q159846", "name": "Warner Bros." }, { "id": "not-a-qid", "name": "x" }] })
    } else if path == "/index/title/movie/646371.json" {
        // Not in the index; Wikidata names it (atlas 0.93.0). The overview is planted: it must not come through.
        json!({ "type": "movie", "id": 646371, "indexed": false, "title": "Diana's Wedding", "year": 2020,
                "originalTitle": "Dianas bryllup", "source": "wikidata", "overview": "TMDB text" })
    } else if path == "/index/title/series/700000.json" {
        json!({ "type": "series", "id": 700000, "indexed": false, "title": "Obscure Show", "source": "wikidata" })
    } else if path == "/index/title/movie/700001.json" {
        // A name from anywhere but Wikidata is not used.
        json!({ "type": "movie", "id": 700001, "indexed": false, "title": "Someone Else's Name", "source": "tmdb" })
    } else if path.starts_with("/index/title/") {
        json!({ "type": "movie", "id": 1, "indexed": false })
    } else {
        return None;
    })
}

async fn stub_atlas() -> (String, Asked) {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let asked: Asked = Arc::default();
    let seen = asked.clone();
    let rendezvous = Arc::new(tokio::sync::Barrier::new(4));
    tokio::spawn(async move {
        loop {
            let (stream, _) = listener.accept().await.unwrap();
            let seen = seen.clone();
            let rendezvous = rendezvous.clone();
            let service = hyper::service::service_fn(move |req: Request<hyper::body::Incoming>| {
                let seen = seen.clone();
                let rendezvous = rendezvous.clone();
                async move {
                    let path = req.uri().path_and_query().unwrap().to_string();
                    // `POST /recommend`: the body is kept as asked (after a `BODY ` marker) and answered with as many
                    // slides as it asks for, the first two Den's own titles, carrying atlas's scoring terms.
                    if req.method() == hyper::Method::POST && path == "/recommend" {
                        let body = req.into_body().collect().await.unwrap().to_bytes();
                        let body = String::from_utf8(body.to_vec()).unwrap();
                        seen.lock().unwrap().push(format!("BODY {body}"));
                        let asked: Value = serde_json::from_str(&body).unwrap();
                        let count = asked["limit"].as_u64().unwrap().min(40);
                        let slides: Vec<Value> = (0..count)
                            .map(|i| {
                                let (kind, id) = match i {
                                    0 => ("movie", 550),
                                    1 => ("series", 1399),
                                    _ => (if i % 2 == 0 { "movie" } else { "series" }, 5000 + i),
                                };
                                let reason = match i {
                                    0 => "similar",
                                    1 => "quality",
                                    _ => "buzz",
                                };
                                json!({ "type": kind, "id": id, "imdbId": "tt0137523", "posterPath": "/p.jpg",
                                        "why": { "score": 0.9, "fit": 0.8, "quality": 0.7, "buzz": 0.1,
                                                 "reason": reason } })
                            })
                            .collect();
                        let answer = json!({ "slides": slides, "unjudged": [], "scorer": "fit-3" });
                        return Ok(hyper::Response::builder()
                            .header("content-type", "application/json")
                            .body(Full::new(Bytes::from(answer.to_string())))
                            .unwrap());
                    }
                    // The schema is read once an hour for the TMDB kinds; the tests count the questions.
                    if path != "/index/schema.json" {
                        seen.lock().unwrap().push(path.clone());
                    }
                    let revalidating = req.headers().get("if-none-match").is_some_and(|v| v == "\"v1\"");
                    // Asked about 1950s titles, the stub is an atlas older than birth-year ranges (den-atlas#85),
                    // which reads a range as a decade and refuses it.
                    let range = path.split(['?', '&', ',', '=']).any(|p| {
                        p.trim_start_matches('-').strip_prefix("born:").is_some_and(|id| id.contains('-'))
                    });
                    if range && path.contains("decade:1950") {
                        let refusal =
                            r#"{"detail":"born: \"1900-1939\" is not an integer","error":"bad_request"}"#;
                        return Ok(hyper::Response::builder()
                            .status(400)
                            .body(Full::new(Bytes::from(refusal)))
                            .unwrap());
                    }
                    // A 1950s question is answered only once all four decade questions are in flight together, which
                    // tells what is asked at once from what is asked in turn without reading a clock. Asked in turn,
                    // the rendezvous times out and the stub records it among the questions.
                    if path.contains("decade:1950") {
                        let together =
                            tokio::time::timeout(std::time::Duration::from_secs(5), rendezvous.wait());
                        if together.await.is_err() {
                            seen.lock().unwrap().push("NOT ASKED AT ONCE".to_owned());
                        }
                    }
                    // One title is stale at once, so asking for it again revalidates.
                    let max_age = if path.contains("/series/1396") { 0 } else { 3600 };
                    let cache_control = format!("public, max-age={max_age}");
                    let resp = match canned(&path) {
                        _ if revalidating => hyper::Response::builder()
                            .status(304)
                            .header("cache-control", cache_control)
                            .body(Full::new(Bytes::new())),
                        Some(body) => hyper::Response::builder()
                            .header("content-type", "application/json")
                            .header("etag", "\"v1\"")
                            .header("cache-control", cache_control)
                            .body(Full::new(Bytes::from(body.to_string()))),
                        None => hyper::Response::builder()
                            .status(404)
                            .body(Full::new(Bytes::from(r#"{"error":"not_found"}"#))),
                    };
                    Ok::<_, std::convert::Infallible>(resp.unwrap())
                }
            });
            tokio::spawn(async move {
                let io = hyper_util::rt::TokioIo::new(stream);
                let _ = hyper::server::conn::http1::Builder::new().serve_connection(io, service).await;
            });
        }
    });
    (format!("http://{addr}"), asked)
}

/// A deterministic local stand-in for Jev. It exercises the real HTTP adapter without any paid request.
async fn stub_facet_provider() -> (String, Asked) {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let asked: Asked = Arc::default();
    let seen = asked.clone();
    tokio::spawn(async move {
        loop {
            let (stream, _) = listener.accept().await.unwrap();
            let seen = seen.clone();
            let service = hyper::service::service_fn(move |req: Request<hyper::body::Incoming>| {
                let seen = seen.clone();
                async move {
                    assert_eq!(req.headers()["authorization"], "Bearer fake-key");
                    let body = req.into_body().collect().await.unwrap().to_bytes();
                    let request: Value = serde_json::from_slice(&body).unwrap();
                    assert_eq!(request["model"], "jev-test-1");
                    assert_eq!(request["questions"]["facet"]["type"], "choice");
                    let state = request["state"].as_str().unwrap();
                    assert!(!state.contains("overview") && !state.contains("TMDB text"));
                    seen.lock().unwrap().push(state.to_owned());
                    let choice = if state.contains("Heat") { "yes" } else { "unknown" };
                    let response = json!({
                        "answers": { "facet": { "type": "choice", "choice": choice } },
                        "model": "jev-test-1",
                        "usage": { "input_tokens": 20, "output_tokens": 0 }
                    });
                    Ok::<_, std::convert::Infallible>(hyper::Response::new(Full::new(Bytes::from(
                        response.to_string(),
                    ))))
                }
            });
            tokio::spawn(async move {
                let io = hyper_util::rt::TokioIo::new(stream);
                let _ = hyper::server::conn::http1::Builder::new().serve_connection(io, service).await;
            });
        }
    });
    (format!("http://{addr}"), asked)
}

fn config(atlas: String) -> crate::config::Config {
    crate::config::Config {
        port: 0,
        atlas: crate::config::Atlas { base: atlas, timeout: std::time::Duration::from_secs(5) },
        public_origin: "https://den.example".into(),
        web_origin: "https://den.example".into(),
        issuer: "https://den.example".into(),
        token_keys: vec![key().verifying_key()],
        rate_per_minute: 600,
        rate_burst: 100,
        metrics_token: Some("m".into()),
        log_requests: false,
        allowed_origins: Vec::new(),
        open_facets: None,
        write: None,
    }
}

struct Server {
    state: Arc<AppState>,
    asked: Asked,
    bearer: String,
}

impl Server {
    async fn new() -> Server {
        let (atlas, asked) = stub_atlas().await;
        let s = Server::with(config(atlas), asked);
        // What the background refresh does at startup: the TMDB kinds as atlas's schema names them.
        assert!(s.state.atlas.refresh_tmdb_kinds(None).await);
        s
    }

    fn with(cfg: crate::config::Config, asked: Asked) -> Server {
        let bearer = format!("Bearer {}", token(&key(), &claims(unix_now())));
        Server { state: Arc::new(AppState::new(cfg)), asked, bearer }
    }

    async fn send(
        &self,
        method: &str,
        path: &str,
        body: &str,
        headers: &[(&str, &str)],
    ) -> (StatusCode, hyper::HeaderMap, String) {
        let mut req = Request::builder().method(method).uri(path);
        for (k, v) in headers {
            req = req.header(*k, *v);
        }
        let resp =
            handle(self.state.clone(), req.body(Full::new(Bytes::from(body.to_owned()))).unwrap()).await;
        let (parts, body) = resp.into_parts();
        let body = String::from_utf8(body.collect().await.unwrap().to_bytes().to_vec()).unwrap();
        (parts.status, parts.headers, body)
    }

    /// A JSON-RPC request with this server's token; the whole JSON-RPC answer.
    async fn rpc(&self, method: &str, params: Value) -> Value {
        let body = json!({ "jsonrpc": "2.0", "id": 7, "method": method, "params": params }).to_string();
        let (status, _, body) = self.send("POST", "/mcp", &body, &[("authorization", &self.bearer)]).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        serde_json::from_str(&body).unwrap()
    }

    /// A tool's answer, as the JSON its text carries, or the error text.
    async fn tool(&self, name: &str, arguments: Value) -> Result<Value, String> {
        let answer = self.rpc("tools/call", json!({ "name": name, "arguments": arguments })).await;
        let result = &answer["result"];
        let text = result["content"][0]["text"].as_str().unwrap().to_owned();
        if result["isError"] == true {
            return Err(text);
        }
        let value: Value = serde_json::from_str(&text).unwrap();
        assert_allowlisted(&value);
        // The same answer as structured content, holding to the tool's declared output schema.
        assert_eq!(result["structuredContent"], value, "{name}");
        conforms(&value, &crate::tools::output_schema(name), name);
        Ok(value)
    }
}

/// `value` holds to `schema` as far as the schemas here go: types, required keys, and the same for what they hold.
fn conforms(value: &Value, schema: &Value, at: &str) {
    let typed = match schema["type"].as_str() {
        Some("object") => value.is_object(),
        Some("array") => value.is_array(),
        Some("string") => value.is_string(),
        Some("integer") => value.is_i64() || value.is_u64(),
        Some("boolean") => value.is_boolean(),
        _ => true,
    };
    assert!(typed, "{at}: {value} is not a {}", schema["type"]);
    for key in schema["required"].as_array().into_iter().flatten().filter_map(Value::as_str) {
        assert!(value.get(key).is_some(), "{at}: {key} is required: {value}");
    }
    for (key, property) in schema["properties"].as_object().into_iter().flatten() {
        if let Some(v) = value.get(key) {
            conforms(v, property, &format!("{at}.{key}"));
        }
    }
    if let (Some(items), Some(list)) = (schema.get("items"), value.as_array()) {
        for v in list {
            conforms(v, items, &format!("{at}[]"));
        }
    }
}

/// No key atlas uses for TMDB's data, or for the numbers behind its ranking, appears anywhere in an answer.
fn assert_allowlisted(value: &Value) {
    const NEVER: &[&str] = &[
        "posterPath",
        "backdropPath",
        "overview",
        "genreIds",
        "imdbId",
        "tmdbId",
        "score",
        "f",
        "pop",
        "voteAverage",
        "votes",
        "rating",
        "popularity",
    ];
    match value {
        Value::Object(map) => {
            for (k, v) in map {
                assert!(!NEVER.contains(&k.as_str()), "{k} reached an answer: {value}");
                assert_allowlisted(v);
            }
        }
        Value::Array(list) => list.iter().for_each(assert_allowlisted),
        Value::String(s) => assert!(s != "TMDB text" && s != "/p.jpg", "TMDB data reached an answer: {s}"),
        _ => {}
    }
}

#[tokio::test]
async fn initialize_and_list_the_tools() {
    let s = Server::new().await;
    let init = s
        .rpc(
            "initialize",
            json!({ "protocolVersion": "2025-06-18", "capabilities": {},
                                           "clientInfo": { "name": "test", "version": "1" } }),
        )
        .await;
    assert_eq!(init["id"], 7);
    assert_eq!(init["result"]["protocolVersion"], "2025-06-18");
    assert_eq!(init["result"]["serverInfo"]["name"], "den-mcp");
    assert!(init["result"]["instructions"].as_str().unwrap().contains("url"));
    let (status, _, body) = s
        .send(
            "POST",
            "/mcp",
            r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
            &[("authorization", &s.bearer)],
        )
        .await;
    assert_eq!((status, body.as_str()), (StatusCode::ACCEPTED, ""), "a notification takes no answer");
    let tools = s.rpc("tools/list", json!({})).await;
    let names: Vec<&str> =
        tools["result"]["tools"].as_array().unwrap().iter().map(|t| t["name"].as_str().unwrap()).collect();
    assert_eq!(
        names,
        [
            "den_search",
            "den_filter_titles",
            "den_filter_values",
            "den_find_people",
            "den_title",
            "den_similar",
            "den_open_facet",
            "search",
            "fetch"
        ]
    );
    for tool in tools["result"]["tools"].as_array().unwrap() {
        assert_eq!(tool["inputSchema"]["type"], "object", "{tool}");
        assert_eq!(tool["outputSchema"]["type"], "object", "{tool}");
        let paid = tool["name"] == "den_open_facet";
        assert_eq!(tool["annotations"]["readOnlyHint"], json!(!paid));
        assert_eq!(tool["annotations"]["idempotentHint"], json!(!paid));
        assert_eq!(tool["annotations"]["openWorldHint"], json!(paid));
        assert!(tool["description"].as_str().unwrap().len() < 800, "a lean description: {}", tool["name"]);
    }
    assert_eq!(s.rpc("ping", json!({})).await["result"], json!({}));
}

#[tokio::test]
async fn open_facet_is_opt_in_and_real_adapter_runs_only_against_the_fake_provider() {
    let disabled = Server::new().await;
    let answer = disabled.tool("den_open_facet", json!({ "question": "unreliable narrator" })).await.unwrap();
    assert_eq!(answer["available"], false);
    assert_eq!(answer["complete"], false);
    assert_eq!(answer["fallback"]["tool"], "den_search");
    assert!(disabled.asked.lock().unwrap().is_empty(), "disabled means no preselection and no provider work");

    let (atlas, atlas_asked) = stub_atlas().await;
    let (endpoint, provider_asked) = stub_facet_provider().await;
    let state_dir = std::env::temp_dir().join(format!(
        "den-mcp-open-facet-e2e-{}-{}",
        std::process::id(),
        crate::unix_now()
    ));
    let mut cfg = config(atlas);
    cfg.open_facets = Some(crate::config::OpenFacets {
        endpoint,
        api_key: "fake-key".into(),
        model: "jev-test-1".into(),
        corpus: "fixture-v1".into(),
        state_dir: state_dir.clone(),
        max_candidates: 2,
        max_calls: 2,
        max_input_tokens: 10_000,
        dollars_per_billion_input_tokens: 42,
        max_cost_nano_usd: 420_000,
        timeout: std::time::Duration::from_secs(2),
    });
    let enabled = Server::with(cfg, atlas_asked);
    let answer = enabled.tool("den_open_facet", json!({ "question": "unreliable narrator" })).await.unwrap();
    assert_eq!(answer["available"], true);
    assert_eq!(answer["preselection"]["requested"], 2);
    assert_eq!(answer["coverage"]["denominator"], 2);
    assert_eq!(answer["coverage"]["yes"], 1);
    assert_eq!(answer["coverage"]["unknown"], 1);
    assert_eq!(answer["results"][0]["title"], "Heat");
    assert_eq!(provider_asked.lock().unwrap().len(), 2);
    // Den's own labels and premise tags reach the provider with the card; atlas's other title facts do not.
    let heat = provider_asked.lock().unwrap().iter().find(|s| s.contains("Heat")).cloned().unwrap();
    assert!(heat.contains("Heist") && heat.contains("tragic"), "{heat}");
    assert!(heat.contains("cop-and-robber-mirror-image"), "{heat}");
    assert!(!heat.contains("Michael Mann") && !heat.contains("Academy Awards"), "{heat}");

    // Persisted decisions make the identical second call free and deterministic.
    let again = enabled.tool("den_open_facet", json!({ "question": "unreliable narrator" })).await.unwrap();
    assert_eq!(again["coverage"], answer["coverage"]);
    assert_eq!(again["usage"]["calls"], 0);
    assert_eq!(provider_asked.lock().unwrap().len(), 2);

    // Asked a third time, the question is queued for a permanent facet; the listing needs the metrics token.
    let (status, _, body) =
        enabled.send("GET", "/open-facets/queue", "", &[("authorization", "Bearer m")]).await;
    assert_eq!(
        (status, serde_json::from_str::<Value>(&body).unwrap()["questions"].clone()),
        (StatusCode::OK, json!([]))
    );
    enabled.tool("den_open_facet", json!({ "question": "Unreliable  Narrator" })).await.unwrap();
    let (_, _, body) = enabled.send("GET", "/open-facets/queue", "", &[("authorization", "Bearer m")]).await;
    let queue: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(queue["questions"][0]["question"], "unreliable narrator");
    assert_eq!(queue["questions"][0]["count"], 3);
    let (status, _, _) = enabled.send("GET", "/open-facets/queue", "", &[]).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    std::fs::remove_dir_all(state_dir).unwrap();
}

#[tokio::test]
async fn calls_past_the_cap_are_told_to_come_back_and_atlas_sees_no_more_than_its_share() {
    let (atlas, asked) = stub_atlas().await;
    let mut cfg = config(atlas);
    cfg.atlas.timeout = std::time::Duration::from_millis(200);
    let s = Server::with(cfg, asked);
    // Every request slot taken: a POST is a 503 before its body is read.
    let held = s.state.request_slots.try_acquire_many(crate::MAX_REQUESTS as u32).unwrap();
    let body = r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#;
    let (status, headers, _) = s.send("POST", "/mcp", body, &[("authorization", &s.bearer)]).await;
    assert_eq!((status, headers.contains_key("retry-after")), (StatusCode::SERVICE_UNAVAILABLE, true));
    drop(held);
    // Every tool slot taken: the call is refused at once, as a result the model can act on, and atlas is not asked.
    let held = s.state.tool_slots.try_acquire_many(crate::MAX_TOOL_CALLS as u32).unwrap();
    let busy = s.tool("den_filter_titles", json!({ "sel": ["genre:80"] })).await.unwrap_err();
    assert!(busy.contains("busy"), "{busy}");
    assert!(s.asked.lock().unwrap().is_empty());
    drop(held);
    // Every request slot to atlas taken: a call waits within atlas's timeout and fails, never adding a request.
    let held = s.state.atlas.in_flight().try_acquire_many(crate::atlas::MAX_IN_FLIGHT as u32).unwrap();
    let waited = s.tool("den_filter_titles", json!({ "sel": ["genre:80"] })).await.unwrap_err();
    assert!(waited.contains("unavailable"), "{waited}");
    assert!(s.asked.lock().unwrap().is_empty());
    drop(held);
    assert!(s.tool("den_filter_titles", json!({ "sel": ["genre:80"] })).await.is_ok());
}

/// Connections open at once are bounded where they are accepted: with every slot held, the next connection is not
/// served until one closes. Measured: 1000 concurrent calls against a 5 s atlas peaked at 7 MB with this, 27 MB without.
#[tokio::test]
async fn connections_past_the_cap_wait_until_one_closes() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let (atlas, _) = stub_atlas().await;
    let state = Arc::new(AppState::new(config(atlas)));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(crate::serve_until(
        listener,
        state,
        std::future::pending(),
        std::time::Duration::from_secs(1),
    ));
    let mut held = Vec::new();
    for _ in 0..crate::MAX_CONNECTIONS {
        held.push(tokio::net::TcpStream::connect(addr).await.unwrap());
    }
    let mut next = tokio::net::TcpStream::connect(addr).await.unwrap();
    next.write_all(b"GET /health HTTP/1.1\r\nhost: x\r\nconnection: close\r\n\r\n").await.unwrap();
    let mut answer = Vec::new();
    let waited =
        tokio::time::timeout(std::time::Duration::from_millis(300), next.read_to_end(&mut answer)).await;
    assert!(waited.is_err(), "answered past the cap: {}", String::from_utf8_lossy(&answer));
    drop(held.pop());
    tokio::time::timeout(std::time::Duration::from_secs(5), next.read_to_end(&mut answer))
        .await
        .unwrap()
        .unwrap();
    assert!(String::from_utf8_lossy(&answer).contains("200 OK"), "{}", String::from_utf8_lossy(&answer));
}

#[tokio::test]
async fn protocol_errors_are_json_rpc_errors() {
    let s = Server::new().await;
    assert_eq!(s.rpc("resources/list", json!({})).await["error"]["code"], crate::mcp::METHOD_NOT_FOUND);
    let unknown = s.rpc("tools/call", json!({ "name": "den_nope", "arguments": {} })).await;
    assert_eq!(unknown["error"]["code"], crate::mcp::INVALID_PARAMS);
    let (_, _, body) = s.send("POST", "/mcp", "{nope", &[("authorization", &s.bearer)]).await;
    assert_eq!(serde_json::from_str::<Value>(&body).unwrap()["error"]["code"], crate::mcp::PARSE_ERROR);
    let (status, headers, _) = s.send("GET", "/mcp", "", &[("authorization", &s.bearer)]).await;
    assert_eq!((status, &headers["allow"]), (StatusCode::METHOD_NOT_ALLOWED, &"POST".parse().unwrap()));
    let (status, _, _) = s
        .send("POST", "/mcp", "{}", &[("authorization", &s.bearer), ("mcp-protocol-version", "1999-01-01")])
        .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    // A batch: answered member by member where the version has batches (2025-03-26, and a request naming none),
    // refused where it doesn't.
    let batch = r#"[{"jsonrpc":"2.0","id":1,"method":"ping"},{"jsonrpc":"2.0","method":"notifications/x"},
                    {"jsonrpc":"2.0","id":2,"method":"tools/list"}]"#;
    for version in [None, Some("2025-03-26")] {
        let mut headers = vec![("authorization", s.bearer.as_str())];
        headers.extend(version.map(|v| ("mcp-protocol-version", v)));
        let (status, _, body) = s.send("POST", "/mcp", batch, &headers).await;
        let replies: Value = serde_json::from_str(&body).unwrap();
        assert_eq!(status, StatusCode::OK);
        assert_eq!(replies.as_array().map(Vec::len), Some(2), "{version:?}: {body}");
        assert_eq!((&replies[0]["id"], &replies[1]["id"]), (&json!(1), &json!(2)));
    }
    let (_, _, body) = s
        .send("POST", "/mcp", batch, &[("authorization", &s.bearer), ("mcp-protocol-version", "2025-06-18")])
        .await;
    assert_eq!(serde_json::from_str::<Value>(&body).unwrap()["error"]["code"], crate::mcp::INVALID_REQUEST);
    // A tool's own failure is a result the model reads, not a protocol error.
    let bad = s.tool("den_search", json!({ "query": "x" })).await;
    assert!(bad.unwrap_err().contains("at least 2"));
}

#[tokio::test]
async fn no_token_is_a_401_that_says_where_to_get_one() {
    let s = Server::new().await;
    let body = r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#;
    let (status, headers, _) = s.send("POST", "/mcp", body, &[]).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(
        headers["www-authenticate"],
        "Bearer realm=\"den\", resource_metadata=\"https://den.example/.well-known/oauth-protected-resource/mcp\""
    );
    let (status, headers, _) = s.send("POST", "/mcp", body, &[("authorization", "Bearer a.b.c")]).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert!(headers["www-authenticate"].to_str().unwrap().contains("error=\"invalid_token\""));
    let (status, _, metadata) = s.send("GET", "/.well-known/oauth-protected-resource/mcp", "", &[]).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        serde_json::from_str::<Value>(&metadata).unwrap(),
        json!({ "resource": "https://den.example/mcp", "authorization_servers": ["https://den.example"],
                "scopes_supported": ["den:search"], "bearer_methods_supported": ["header"], "resource_name": "Den" })
    );
    // Another site's page cannot drive a browser-held token here.
    let (status, _, _) = s
        .send("POST", "/mcp", body, &[("authorization", &s.bearer), ("origin", "https://evil.example")])
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (status, _, _) = s
        .send("POST", "/mcp", body, &[("authorization", &s.bearer), ("origin", "https://den.example")])
        .await;
    assert_eq!(status, StatusCode::OK);
}

#[tokio::test]
async fn a_session_past_its_rate_is_told_when_to_come_back() {
    let (atlas, asked) = stub_atlas().await;
    let s = Server::with(crate::config::Config { rate_burst: 2, rate_per_minute: 1, ..config(atlas) }, asked);
    let body = r#"{"jsonrpc":"2.0","id":1,"method":"ping"}"#;
    for _ in 0..2 {
        assert_eq!(s.send("POST", "/mcp", body, &[("authorization", &s.bearer)]).await.0, StatusCode::OK);
    }
    let (status, headers, _) = s.send("POST", "/mcp", body, &[("authorization", &s.bearer)]).await;
    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS);
    assert!(headers.contains_key("retry-after"));
}

#[tokio::test]
async fn search_answers_titles_people_and_what_it_understood() {
    let s = Server::new().await;
    let answer = s
        .tool("den_search", json!({ "query": "slow-burn 90s thrillers", "language": "SV", "limit": 5 }))
        .await
        .unwrap();
    assert_eq!(
        s.asked.lock().unwrap()[0],
        "/index/query.json?q=slow-burn%2090s%20thrillers&language=sv&skip=0&limit=5"
    );
    assert_eq!(
        answer["results"][0],
        json!({ "type": "movie", "id": 949, "title": "Heat", "year": 1995, "genre": "Crime", "language": "sv",
                "url": "https://den.example/movie/949-heat" })
    );
    assert_eq!(answer["results"][1]["url"], "https://den.example/tv/1396-breaking-bad");
    assert_eq!(
        answer["understood"],
        json!({ "country": "SE", "decade": 1990, "labels": ["Slow Burn"], "genres": ["Thriller"] })
    );
    assert_eq!(
        answer["people"],
        json!([{ "id": "Q1", "name": "Ann Actor", "credits": 3, "url": "https://den.example/person/77-ann-actor" }])
    );
    assert!(answer["corpus"].as_str().unwrap().contains("not every title"));
    // A hit named only by TMDB is left out and counted; a parameter atlas did not apply is named.
    assert_eq!(answer["results"].as_array().unwrap().len(), 2);
    assert!(answer["left_out"].as_str().unwrap().starts_with("1 "));
    assert_eq!(answer["not_applied"], json!(["country=FI"]));
    // Search's count is how many titles the words reached, said as such and never as a total.
    assert_eq!(answer["candidates"], 3);
    assert!(answer.get("total").is_none());
    assert!(answer["candidates_note"].as_str().unwrap().contains("not a count"));
    assert!(answer.get("exclusion_note").is_none());
    // An exclusion read and matched to nothing says nothing was left out, and where to leave it out instead.
    let gore = s.tool("den_search", json!({ "query": "heists without gore" })).await.unwrap();
    assert!(gore["exclusion_note"].as_str().unwrap().contains("-warning:"), "{gore}");
    // A language by name, and a series' broadcaster by its Q-id.
    s.tool("den_search", json!({ "query": "noir", "language": "Swedish", "broadcaster": "q907311" }))
        .await
        .unwrap();
    assert!(s
        .asked
        .lock()
        .unwrap()
        .contains(&"/index/query.json?q=noir&language=sv&broadcaster=Q907311&skip=0&limit=10".to_owned()));
    assert!(s.tool("den_search", json!({ "query": "noir", "broadcaster": "Netflix" })).await.is_err());
}

#[tokio::test]
async fn filter_titles_builds_the_canonical_url_and_refuses_ratings() {
    let s = Server::new().await;
    let answer = s
        .tool("den_filter_titles", json!({ "type": "movie", "sel": ["language:SV", "genre:80", "decade:1995"], "page": 1, "limit": 10 }))
        .await
        .unwrap();
    assert_eq!(
        s.asked.lock().unwrap()[0],
        "/index/filter/movie/titles.json?sel=decade:1990,genre:80,language:sv&skip=10&limit=10"
    );
    assert_eq!((answer["total"].clone(), answer["more"].clone()), (json!(31), json!(true)));
    assert_eq!(answer["unknown_values"], json!(["mood:tense"]));
    assert_eq!(answer["out_of"], "47,613 indexed titles");
    // How much of the type each applied kind is on record for; a TMDB kind's share is never said.
    assert_eq!(answer["on_record"], json!({ "language": "27% of films" }));
    // Only popular order for now, and another is said rather than faked.
    let newest =
        s.tool("den_filter_titles", json!({ "sel": ["genre:80"], "order": "newest" })).await.unwrap();
    assert!(newest["order_note"].as_str().unwrap().contains("can't order titles by newest"));
    assert!(s.tool("den_filter_titles", json!({ "order": "best" })).await.is_err());
    // TMDB's kinds are refused: the two this server knows, and one only atlas's schema names.
    for sel in ["rating:8", "character:walter white", "futuretmdb:1"] {
        let refused = s.tool("den_filter_titles", json!({ "sel": [sel] })).await.unwrap_err();
        assert!(refused.contains("not offered"), "{sel}: {refused}");
    }
    // Den's own vocabulary, whatever the case or separators, said back; a value Den lacks refused with the nearest.
    let read = s
        .tool(
            "den_filter_titles",
            json!({ "sel": ["genre:action", "mood:tense edge of seat", "language:Swedish", "region:SCANDINAVIAN"] }),
        )
        .await
        .unwrap();
    assert_eq!(
        read["read_as"],
        json!([
            "genre:action as genre:28",
            "mood:tense edge of seat as mood:Tense/Edge-of-seat",
            "region:SCANDINAVIAN as region:scandinavian"
        ])
    );
    let asked = s.asked.lock().unwrap().clone();
    assert!(
        asked.contains(
            &"/index/filter/all/titles.json?sel=genre:28,language:sv,mood:Tense%2FEdge-of-seat,region:scandinavian"
                .to_owned()
        ),
        "{asked:?}"
    );
    let unknown = s.tool("den_filter_titles", json!({ "sel": ["mood:tense"] })).await.unwrap_err();
    assert!(unknown.contains("Nearest: Tense/Edge-of-seat"), "{unknown}");
    assert!(s
        .tool("den_filter_titles", json!({ "sel": ["genre:nonsense"] }))
        .await
        .unwrap_err()
        .contains("Nearest"));
    // Refused as another tool's: a title like another, and a person trait.
    assert!(s
        .tool("den_filter_titles", json!({ "sel": ["like:movie-1"] }))
        .await
        .unwrap_err()
        .contains("den_similar"));
    assert!(s
        .tool("den_filter_titles", json!({ "sel": ["gender:Q1"] }))
        .await
        .unwrap_err()
        .contains("den_find_people"));
}

#[tokio::test]
async fn filter_values_resolve_names_title_kinds_and_person_traits() {
    let s = Server::new().await;
    let nolan = s.tool("den_filter_values", json!({ "kind": "person", "q": "Nolan" })).await.unwrap();
    // A person comes with their Den Web page.
    assert_eq!(
        nolan["values"],
        json!([{ "id": "Q25191", "name": "Christopher Nolan", "count": 12,
                 "url": "https://den.example/person/525-christopher-nolan" }])
    );
    assert!(s.asked.lock().unwrap().contains(&"/index/filter/all/values/person.json?q=nolan".to_owned()));
    // A short list comes whole from counts.json, named: "Swedish" finds sv whatever the kind calls it.
    let swedish = s.tool("den_filter_values", json!({ "kind": "language", "q": "Swedish" })).await.unwrap();
    assert_eq!(swedish["values"], json!([{ "id": "sv", "name": "Swedish", "count": 3 }]));
    let moods = s.tool("den_filter_values", json!({ "kind": "mood" })).await.unwrap();
    assert_eq!(moods["values"].as_array().unwrap().len(), 2);
    assert_eq!(moods["complete"], true);
    let gender = s.tool("den_filter_values", json!({ "kind": "gender", "q": "fem" })).await.unwrap();
    assert_eq!(gender["values"], json!([{ "id": "Q6581072", "name": "female", "people": 2 }]));
    // Atlas's trait lookup where it answers (den-atlas#80), its `complete` passed through.
    let iceland =
        s.tool("den_filter_values", json!({ "kind": "citizenship", "q": "Iceland" })).await.unwrap();
    assert_eq!(iceland["values"], json!([{ "id": "Q189", "name": "Iceland", "people": 4 }]));
    assert_eq!(iceland["complete"], true);
    // Where it doesn't (a 404), the commonest from people/counts.json, never called complete when atlas didn't say
    // so; a country named in q is its citizenship item from Wikidata's table all the same.
    let sweden = s.tool("den_filter_values", json!({ "kind": "citizenship", "q": "Sweden" })).await.unwrap();
    assert_eq!(sweden["values"], json!([{ "id": "Q34", "name": "Sweden" }]));
    assert_eq!(sweden["complete"], false);
    assert!(sweden["note"].as_str().unwrap().contains("commonest"));
    let overview = s.tool("den_filter_values", json!({ "sel": ["country:se"] })).await.unwrap();
    assert_eq!(overview["kinds"]["genre"][0], json!({ "id": "18", "name": "Drama", "count": 30 }));
    assert_eq!(overview["kinds"]["person"][0], json!({ "id": "Q1", "name": "Ann Actor", "count": 3 }));
    assert!(overview["kinds"].get("rating").is_none(), "ratings are not offered");
    assert!(s.tool("den_filter_values", json!({ "kind": "rating" })).await.is_err());
}

#[tokio::test]
async fn people_by_traits_and_an_age_range() {
    let s = Server::new().await;
    // A birth-year range is one question, its trait spelled and placed as atlas's canonical URL has it.
    let year = crate::year_of(unix_now());
    let answer = s
        .tool(
            "den_find_people",
            json!({ "sel": ["decade:2020"], "role": "cast", "gender": "male",
                                         "born_min": 1975, "born_max": 1985, "type": "movie" }),
        )
        .await
        .unwrap();
    assert_eq!(
        *s.asked.lock().unwrap(),
        ["/index/filter/movie/people.json?sel=decade:2020&traits=born:1975-1985,gender:Q6581097,role:cast"]
    );
    let people = answer["results"].as_array().unwrap();
    assert_eq!(people.len(), 1);
    assert_eq!(
        people[0],
        json!({ "id": "Q1976", "name": "Actor 1976", "credits": 4, "roles": ["cast"], "gender": ["male"],
                "citizenship": ["Sweden"], "born": "1976-05-01", "age": year - 1976,
                "url": "https://den.example/person/99-actor-1976",
                "known_for": [{ "type": "movie", "id": 949, "title": "Heat", "year": 1995, "genre": "Crime",
                                "language": "sv", "url": "https://den.example/movie/949-heat" }] })
    );
    assert_eq!(answer["on_record"]["gender"], "98% of credited people");
    assert!(answer["notes"][0].as_str().unwrap().contains("not complete"));
    assert!(answer["notes"][1].as_str().unwrap().contains("±1"), "{answer}");
    assert_eq!(answer["total"], 1);
    // An age range is the birth years it counts back to; an open end stays open, and an end atlas cannot name is
    // held to the years it can.
    let last = |s: &Server| s.asked.lock().unwrap().last().unwrap().clone();
    s.tool("den_find_people", json!({ "age_min": 30, "age_max": 50 })).await.unwrap();
    assert_eq!(last(&s), format!("/index/filter/all/people.json?traits=born:{}-{}", year - 51, year - 30));
    s.tool("den_find_people", json!({ "age_min": 30 })).await.unwrap();
    assert_eq!(last(&s), format!("/index/filter/all/people.json?traits=born:-{}", year - 30));
    s.tool("den_find_people", json!({ "born_min": 1990, "role": "director" })).await.unwrap();
    assert_eq!(last(&s), "/index/filter/all/people.json?traits=born:1990-,role:director");
    s.tool("den_find_people", json!({ "born_min": 1500, "born_max": 1850 })).await.unwrap();
    assert_eq!(last(&s), "/index/filter/all/people.json?traits=born:1800-1850");
    assert!(s.tool("den_find_people", json!({ "born_min": 1990, "born_max": 1980 })).await.is_err());
    // A range pages like any list: past the first hundred people too.
    s.tool("den_find_people", json!({ "age_max": 40, "page": 6, "limit": 20 })).await.unwrap();
    assert_eq!(
        last(&s),
        format!("/index/filter/all/people.json?traits=born:{}-&skip=120&limit=20", year - 41)
    );
    assert!(s.tool("den_find_people", json!({ "gender": "robot" })).await.is_err());
    // A citizenship by name or code is its Wikidata item, and the answer says how it was read.
    let swedes =
        s.tool("den_find_people", json!({ "citizenship": ["Swedish"], "type": "movie" })).await.unwrap();
    assert!(s.asked.lock().unwrap().last().unwrap().contains("traits=citizenship:Q34"));
    assert_eq!(swedes["read_as"], json!(["citizenship Swedish as Sweden (Q34)"]));
    let danes = s.tool("den_find_people", json!({ "citizenship": ["DK"], "type": "movie" })).await.unwrap();
    assert!(danes["read_as"][0].as_str().unwrap().contains("Q756617"));
    assert!(s.tool("den_find_people", json!({ "citizenship": ["Narnia"] })).await.is_err());
    // Where they were born: a place by Q-id; a country by name, code or Q-id, sent as the code or item.
    let nigerians = s
        .tool("den_find_people", json!({ "birthcountry": ["Nigerian", "Q15180"], "birthplace": ["q1754"] }))
        .await
        .unwrap();
    assert_eq!(
        s.asked.lock().unwrap().last().unwrap(),
        "/index/filter/all/people.json?traits=birthcountry:NG|Q15180,birthplace:Q1754"
    );
    assert_eq!(nigerians["read_as"], json!(["birthcountry Nigerian as Nigeria (NG)"]));
    assert!(s.tool("den_find_people", json!({ "birthcountry": ["Narnia"] })).await.is_err());
    assert!(s.tool("den_find_people", json!({ "birthplace": ["Stockholm"] })).await.is_err(), "a Q-id");
    // A birth trait is a person's, never a title filter.
    assert!(s.tool("den_filter_titles", json!({ "sel": ["birthcountry:SE"] })).await.is_err());
}

/// Awards by ceremony and a source work's author are title kinds, spelled as atlas spells them.
#[tokio::test]
async fn awards_and_source_authors_filter_titles() {
    let s = Server::new().await;
    let last = |s: &Server| s.asked.lock().unwrap().last().unwrap().clone();
    s.tool(
        "den_filter_titles",
        json!({ "type": "movie", "sel": ["won:q19020", "author:Q39829", "-award:Q42369"] }),
    )
    .await
    .unwrap();
    assert_eq!(last(&s), "/index/filter/movie/titles.json?sel=author:Q39829,-award:Q42369,won:Q19020");
    s.tool("den_filter_values", json!({ "kind": "award", "q": "Cannes" })).await.unwrap();
    assert_eq!(last(&s), "/index/filter/all/values/award.json?q=cannes");
    assert!(s.tool("den_filter_titles", json!({ "sel": ["won:Oscar"] })).await.is_err(), "a ceremony's Q-id");
}

/// Several values of one trait or kind in one list are either; separate items, or a list of lists, all hold. Each is
/// one item in atlas's canonical spelling, its `|` sent literally.
#[tokio::test]
async fn either_groups_are_one_item_each() {
    let s = Server::new().await;
    let last = |s: &Server| s.asked.lock().unwrap().last().unwrap().clone();
    let answer = s
        .tool(
            "den_find_people",
            json!({ "type": "movie", "sel": ["decade:2020"], "citizenship": ["American", "British"],
                    "role": ["director", "cast"] }),
        )
        .await
        .unwrap();
    assert_eq!(
        last(&s),
        "/index/filter/movie/people.json?sel=decade:2020&traits=citizenship:Q145|Q30,role:cast|director"
    );
    assert_eq!(answer["read_as"].as_array().unwrap().len(), 2, "{answer}");
    // A single string still works, and a list of lists is dual citizens.
    s.tool("den_find_people", json!({ "type": "movie", "citizenship": [["US"], ["GB"]], "role": "cast" }))
        .await
        .unwrap();
    assert_eq!(last(&s), "/index/filter/movie/people.json?traits=citizenship:Q145,citizenship:Q30,role:cast");
    s.tool(
        "den_filter_titles",
        json!({ "type": "movie", "sel": ["country:Italy|France", "-genre:horror|27"] }),
    )
    .await
    .unwrap();
    assert_eq!(last(&s), "/index/filter/movie/titles.json?sel=country:FR|IT,-genre:27");
    // A value atlas did not recognise is named in a note; the rest applied.
    let unknown = s.tool("den_filter_titles", json!({ "sel": ["country:FR|IT"] })).await.unwrap();
    assert!(unknown["notes"][0].as_str().unwrap().starts_with("mood:tense wasn't recognised"), "{unknown}");
    // A kind counted under its own either-group is counted without it, and the answer says so.
    let values =
        s.tool("den_filter_values", json!({ "kind": "company", "sel": ["company:Q1|Q2"] })).await.unwrap();
    assert!(
        values["counts_note"].as_str().unwrap().contains("without your company either-group"),
        "{values}"
    );
    assert!(s.tool("den_filter_titles", json!({ "sel": ["country:FR|"] })).await.is_err());
}

/// An atlas older than birth-year ranges refuses one; the range is then asked by decade, the decades at once: four
/// slow questions take about as long as one, not four times as long. The stub answers none of the four until all are
/// in flight, and the order they arrive in is not guaranteed, so the decades are compared as a set.
#[tokio::test]
async fn an_atlas_without_ranges_is_asked_by_decade_at_once() {
    let s = Server::new().await;
    let args = json!({ "sel": ["decade:1950"], "born_min": 1900, "born_max": 1939 });
    let answer = s.tool("den_find_people", args).await.unwrap();
    let mut asked = s.asked.lock().unwrap().clone();
    // The refused range comes first: the decades are asked only once it has been refused.
    assert_eq!(asked[0], "/index/filter/all/people.json?sel=decade:1950&traits=born:1900-1939");
    let mut decades = asked.split_off(1);
    decades.sort();
    assert_eq!(
        decades,
        [1900, 1910, 1920, 1930]
            .map(|d| format!("/index/filter/all/people.json?sel=decade:1950&traits=born:{d}")),
        "one question a decade, all in flight together"
    );
    let notes = answer["notes"].to_string();
    assert!(notes.contains("asked by decade"), "{answer}");
    // Held to the years there: the 1976 the stub answers every decade with is outside them.
    assert!(answer["results"].as_array().unwrap().is_empty(), "{answer}");
    // Merging decades reaches only each one's first hundred people.
    let far = json!({ "sel": ["decade:1950"], "born_min": 1900, "born_max": 1939, "page": 6, "limit": 20 });
    assert!(s.tool("den_find_people", far).await.unwrap_err().contains("within 100"));
}

#[tokio::test]
async fn people_sort_as_asked_or_say_the_order_they_came_in() {
    let s = Server::new().await;
    let notes = |answer: &Value| {
        answer["notes"].as_array().unwrap().iter().map(|n| n.to_string()).collect::<String>()
    };
    let by_name = s.tool("den_find_people", json!({ "sel": ["decade:2020"], "sort": "name" })).await.unwrap();
    assert_eq!(s.asked.lock().unwrap()[0], "/index/filter/all/people.json?sel=decade:2020&order=name");
    assert!(notes(&by_name).contains("Sorted by name."), "{by_name}");
    // Prominence is atlas's default, so it is not spelled; an atlas that names no order ordered by credits.
    let default = s.tool("den_find_people", json!({ "sel": ["decade:2010"] })).await.unwrap();
    // A default page is atlas's own (24), so the question is spelled exactly as Den Web asks it.
    assert_eq!(s.asked.lock().unwrap()[1], "/index/filter/all/people.json?sel=decade:2010");
    assert!(notes(&default).contains("Sorted by credits"), "{default}");
    let youngest =
        s.tool("den_find_people", json!({ "sel": ["decade:2000"], "sort": "youngest" })).await.unwrap();
    assert!(s.asked.lock().unwrap()[2].contains("order=born_desc"));
    assert!(notes(&youngest).contains("can't sort people by youngest"), "{youngest}");
    assert!(s.tool("den_find_people", json!({ "sort": "fame" })).await.is_err());
    // Living leaves out the actor born 1984, who has died, and says the page may be short.
    let living = s
        .tool("den_find_people", json!({ "born_min": 1980, "born_max": 1985, "living": true }))
        .await
        .unwrap();
    assert!(living["results"].as_array().unwrap().is_empty(), "{living}");
    assert!(notes(&living).contains("1 who have died were left out"), "{living}");
}

#[tokio::test]
async fn a_title_is_its_facts_and_an_unindexed_one_says_so() {
    let s = Server::new().await;
    let heat = s.tool("den_title", json!({ "type": "movie", "id": 949 })).await.unwrap();
    assert_eq!(heat["url"], "https://den.example/movie/949-heat");
    assert_eq!(heat["subgenres"], json!(["Heist"]));
    assert_eq!(heat["plot_facets"], json!({ "ending": "tragic" }));
    assert_eq!(
        heat["directors_writers"],
        json!([{ "id": "Q1", "name": "Michael Mann", "url": "https://den.example/person/638-michael-mann" }])
    );
    assert_eq!(heat["cast"], json!([{ "id": "Q2", "name": "Al Pacino" }]));
    assert!(heat["attribution"].as_str().unwrap().contains("CC BY-SA"));
    // Its studios from their own route, each a Q-id and a name; and the makers said to be one list.
    assert_eq!(heat["studios"], json!([{ "id": "Q159846", "name": "Warner Bros." }]));
    assert!(heat["makers_note"].as_str().unwrap().contains("one list"));
    assert_eq!(
        heat["awards"],
        json!([{ "id": "Q19020", "name": "Academy Awards", "won": false },
               { "id": "Q1011547", "name": "Golden Globe Awards", "won": true }])
    );
    let unknown = s.tool("den_title", json!({ "type": "movie", "id": 1 })).await.unwrap();
    assert_eq!(unknown["indexed"], false);
    assert!(s.tool("den_title", json!({ "type": "tv", "id": 1 })).await.is_err(), "series, not tv");
}

/// ChatGPT's research pair: `search` gives ids and urls, `fetch` a title's facts as text, both through the same
/// allowlist as the den_ tools.
#[tokio::test]
async fn search_and_fetch_answer_in_the_research_shape() {
    let s = Server::new().await;
    let found = s.tool("search", json!({ "query": "slow-burn 90s thrillers" })).await.unwrap();
    assert_eq!(
        found["results"][0],
        json!({ "id": "movie:949", "title": "Heat (1995)", "url": "https://den.example/movie/949-heat" })
    );
    assert_eq!(found["results"][1]["id"], "series:1396");
    let heat = s.tool("fetch", json!({ "id": "movie:949" })).await.unwrap();
    assert_eq!((&heat["id"], &heat["title"]), (&json!("movie:949"), &json!("Heat (1995)")));
    assert_eq!(heat["url"], "https://den.example/movie/949-heat");
    let text = heat["text"].as_str().unwrap();
    for line in [
        "Heat (1995), a film.",
        "Subgenres: Heist.",
        "Plot: ending tragic.",
        "Directors and writers: Michael Mann.",
        "Awards: nominated at Academy Awards, won at Golden Globe Awards.",
    ] {
        assert!(text.contains(line), "{line}: {text}");
    }
    assert!(!text.contains("TMDB text"));
    assert!(heat["metadata"]["attribution"].as_str().unwrap().contains("CC BY-SA"));
    assert!(s.tool("fetch", json!({ "id": "movie:1" })).await.unwrap_err().contains("nothing on"));
    assert!(s.tool("fetch", json!({ "id": "949" })).await.is_err());
}

#[tokio::test]
async fn similar_to_one_title_narrowed_and_to_several_interleaved() {
    let s = Server::new().await;
    let heat = s
        .tool(
            "den_similar",
            json!({ "titles": [{ "type": "movie", "id": 949 }], "sel": ["region:Scandinavian"] }),
        )
        .await
        .unwrap();
    assert!(s
        .asked
        .lock()
        .unwrap()
        .contains(&"/index/filter/all/titles.json?sel=like:movie-949,region:scandinavian".to_owned()));
    assert_eq!(heat["results"][1]["url"], "https://den.example/tv/2-the-bridge");
    let both = s
        .tool(
            "den_similar",
            json!({ "titles": [{ "type": "movie", "id": 949 }, { "type": "movie", "id": 550 }] }),
        )
        .await
        .unwrap();
    let ids: Vec<u64> =
        both["results"].as_array().unwrap().iter().map(|t| t["id"].as_u64().unwrap()).collect();
    assert_eq!(ids, [1, 2, 3], "first of each, then second of each, each title once");
}

#[tokio::test]
async fn an_answer_is_kept_and_revalidated_by_etag() {
    let s = Server::new().await;
    let args = json!({ "type": "movie", "id": 949 });
    s.tool("den_title", args.clone()).await.unwrap();
    s.tool("den_title", args).await.unwrap();
    // The title and its studios, each asked once: the second answer came from memory.
    assert_eq!(s.asked.lock().unwrap().len(), 2, "the second answer came from memory");
    assert_eq!(s.state.atlas.used(), [2, 0, 2, 0]);
    // Stale: asked again with its ETag, and atlas's 304 is the cached answer.
    let stale = json!({ "type": "series", "id": 1396 });
    s.tool("den_title", stale.clone()).await.unwrap();
    assert_eq!(s.tool("den_title", stale).await.unwrap()["indexed"], false);
    assert_eq!(s.state.atlas.used(), [2, 1, 3, 0]);
    let (status, _, metrics) = s.send("GET", "/metrics", "", &[("authorization", "Bearer m")]).await;
    assert_eq!(status, StatusCode::OK);
    assert!(
        metrics.contains("mcp_tool_calls_total{tool=\"den_title\",outcome=\"ok\",caller=\"guest\"} 4"),
        "{metrics}"
    );
    assert_eq!(s.send("GET", "/metrics", "", &[]).await.0, StatusCode::NOT_FOUND);
    let (status, headers, body) = s.send("HEAD", "/metrics", "", &[("authorization", "Bearer m")]).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(headers["content-type"], "text/plain; version=0.0.4; charset=utf-8");
    assert!(body.is_empty(), "HEAD rendered or sent the exposition");
    for method in ["POST", "PUT", "DELETE", "OPTIONS"] {
        assert_eq!(s.send(method, "/metrics", "", &[]).await.0, StatusCode::NOT_FOUND, "{method}");
        let (status, headers, _) = s.send(method, "/metrics", "", &[("authorization", "Bearer m")]).await;
        assert_eq!(status, StatusCode::METHOD_NOT_ALLOWED, "{method}");
        assert_eq!(headers["allow"], "GET, HEAD", "{method}");
    }
}

#[tokio::test]
async fn health_is_ok_with_keys_and_degraded_without() {
    let s = Server::new().await;
    assert_eq!(s.send("GET", "/health", "", &[]).await.2, r#"{"status":"ok"}"#);
    let (atlas, asked) = stub_atlas().await;
    let keyless = Server::with(crate::config::Config { token_keys: vec![], ..config(atlas) }, asked);
    assert!(keyless.send("GET", "/health", "", &[]).await.2.contains("no_token_keys"));
}

// ---- library writes (den-spec wire/assistant-v1.md)

/// den-spec's `vectors/assistant-v1.json` `fixed`, the part den-mcp uses: its own token key, a token's `dw` claim and
/// the `sub` it is bound to, the grant it holds, and the library's drop-box key.
fn fixed() -> Value {
    serde_json::from_str(include_str!("../testdata/assistant-v1.json")).unwrap()
}

fn seed(key: &Value) -> [u8; 32] {
    let hex = key["seed"].as_str().unwrap();
    (0..32)
        .map(|i| u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).unwrap())
        .collect::<Vec<_>>()
        .try_into()
        .unwrap()
}

/// What each call den-edge received: method, path, `Authorization`, body.
type EdgeLog = Arc<Mutex<Vec<(String, String, String, String)>>>;

/// A stand-in for den-edge's `/assistant/dropbox` and `/assistant/append`, answering as told.
async fn stub_edge(dropbox: (u16, Value), append: (u16, Value)) -> (String, EdgeLog) {
    stub_edge_with(dropbox, append, (404, json!({ "error": "no_projection" }))).await
}

/// The same, also answering `GET /assistant/projection`.
async fn stub_edge_with(
    dropbox: (u16, Value),
    append: (u16, Value),
    projection: (u16, Value),
) -> (String, EdgeLog) {
    stub_edge_all(EdgeAnswers {
        dropbox,
        append,
        projection,
        tv: (200, json!({ "online": true, "lastSeenAt": 1_790_000_000_000u64 })),
        requests: vec![(200, json!({ "state": "taken" }))],
        results: vec![],
    })
    .await
}

/// Everything the stand-in den-edge answers. `requests` is `GET /assistant/request/{seq}`'s answers in turn, the
/// last repeating. `results` is what the TV has said by each `GET /play/result/…` in turn, the last repeating: result
/// bodies the stand-in seals for the id of the last request appended, as the TV that opened it would.
#[derive(Clone)]
struct EdgeAnswers {
    dropbox: (u16, Value),
    append: (u16, Value),
    projection: (u16, Value),
    tv: (u16, Value),
    requests: Vec<(u16, Value)>,
    results: Vec<Vec<Value>>,
}

async fn stub_edge_all(answers: EdgeAnswers) -> (String, EdgeLog) {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let log: EdgeLog = Arc::default();
    let seen = log.clone();
    let polled = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let read = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    tokio::spawn(async move {
        loop {
            let (stream, _) = listener.accept().await.unwrap();
            let (seen, answers, polled, read) = (seen.clone(), answers.clone(), polled.clone(), read.clone());
            let service = hyper::service::service_fn(move |req: Request<hyper::body::Incoming>| {
                let (seen, answers, polled, read) =
                    (seen.clone(), answers.clone(), polled.clone(), read.clone());
                async move {
                    let (parts, body) = req.into_parts();
                    let body = String::from_utf8(body.collect().await.unwrap().to_bytes().to_vec()).unwrap();
                    let authorization = parts.headers["authorization"].to_str().unwrap().to_owned();
                    let path = parts.uri.path().to_owned();
                    let with_query = parts.uri.path_and_query().unwrap().to_string();
                    seen.lock().unwrap().push((parts.method.to_string(), with_query, authorization, body));
                    let (status, answer) = match path.as_str() {
                        "/assistant/dropbox" => answers.dropbox,
                        "/assistant/projection" => answers.projection,
                        "/assistant/tv" => answers.tv,
                        p if p.starts_with("/assistant/request/") => {
                            let n = polled.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                            answers.requests[n.min(answers.requests.len() - 1)].clone()
                        }
                        p if p.starts_with("/play/result/") => {
                            let n = read.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                            let said = answers
                                .results
                                .get(n)
                                .or(answers.results.last())
                                .cloned()
                                .unwrap_or_default();
                            // The TV's word on the request it opened: sealed under that request's id.
                            let appended = seen
                                .lock()
                                .unwrap()
                                .iter()
                                .rev()
                                .find(|c| c.1 == "/assistant/append")
                                .cloned();
                            let sealed: Vec<String> = match appended {
                                Some(call) => {
                                    let body: Value = serde_json::from_str(&call.3).unwrap();
                                    let id = device_accepts_from(
                                        body["sealed"].as_str().unwrap(),
                                        den_assistant::Queue::Tv,
                                    )
                                    .id;
                                    said.iter()
                                        .enumerate()
                                        .map(|(i, result)| crate::results::seal(&id, result, [i as u8; 12]))
                                        .collect()
                                }
                                None => Vec::new(),
                            };
                            (200, json!({ "results": sealed }))
                        }
                        _ => answers.append,
                    };
                    Ok::<_, std::convert::Infallible>(
                        hyper::Response::builder()
                            .status(status)
                            .header("content-type", "application/json")
                            .body(Full::new(Bytes::from(answer.to_string())))
                            .unwrap(),
                    )
                }
            });
            tokio::spawn(async move {
                let io = hyper_util::rt::TokioIo::new(stream);
                let _ = hyper::server::conn::http1::Builder::new().serve_connection(io, service).await;
            });
        }
    });
    (format!("http://{addr}"), log)
}

fn dropbox_answer() -> (u16, Value) {
    let f = fixed();
    (200, json!({ "library": f["library"], "pk": f["dropbox"]["public"], "kid": f["dropbox"]["kid"] }))
}

fn queued() -> (u16, Value) {
    (200, json!({ "seq": 1, "queued": 1 }))
}

/// A server holding den-mcp's token key from the vectors and calling `edge`; its bearer is a token for the vectors'
/// session with `scope` and, when given, the vectors' `dw`.
fn write_server(edge: &str, scope: &str, dw: Option<&str>) -> Server {
    let f = fixed();
    let cfg = crate::config::Config {
        write: Some(crate::config::Write {
            key: seed(&f["mcp"]),
            edge: edge.to_owned(),
            tv_wait: std::time::Duration::from_millis(1500),
            result_wait: std::time::Duration::from_millis(6000),
        }),
        ..config("http://127.0.0.1:1".into())
    };
    let mut s = Server::with(cfg, Asked::default());
    let mut c = claims(unix_now());
    c["sub"] = f["sub"].clone();
    c["scope"] = scope.into();
    if let Some(dw) = dw {
        c["dw"] = dw.into();
    }
    s.bearer = format!("Bearer {}", token(&key(), &c));
    s
}

fn granted(edge: &str) -> Server {
    write_server(edge, "den:search den:library.write", fixed()["claim"].as_str())
}

/// A device's view of the queued request: it opens with the library's drop-box key and is checked against a grant
/// that allows every op, at the time den-mcp stamped it.
fn device_accepts(sealed: &str) -> den_assistant::Accepted {
    device_accepts_from(sealed, den_assistant::Queue::Library)
}

/// The same for a request drained from `queue`, with the TV awake since a minute ago.
fn device_accepts_from(sealed: &str, queue: den_assistant::Queue) -> den_assistant::Accepted {
    let f = fixed();
    let public: [u8; 32] =
        den_assistant::b64url_decode(f["grant"]["public"].as_str().unwrap()).unwrap().try_into().unwrap();
    let grants = std::collections::BTreeMap::from([(
        f["grant"]["id"].as_str().unwrap().to_owned(),
        den_assistant::Grant {
            public,
            ops: den_assistant::GRANT_OPS.map(String::from).to_vec(),
            cap: 100,
            revoked: false,
            expires: u64::MAX,
            play: true,
        },
    )]);
    let now = unix_now() * 1000;
    den_assistant::check_queue(
        &[seed(&f["dropbox"])],
        f["library"].as_str().unwrap(),
        sealed,
        &grants,
        &std::collections::BTreeMap::new(),
        now,
        queue,
        Some(now - 60_000),
    )
    .unwrap()
}

fn sealed_of(log: &EdgeLog, nth: usize) -> String {
    let body = log.lock().unwrap().iter().filter(|c| c.1 == "/assistant/append").nth(nth).unwrap().3.clone();
    serde_json::from_str::<Value>(&body).unwrap()["sealed"].as_str().unwrap().to_owned()
}

#[test]
fn the_vectors_token_claim_opens_for_its_own_session_only() {
    let f = fixed();
    let secret = seed(&f["mcp"]);
    let grant =
        den_assistant::open_claim(&secret, f["sub"].as_str().unwrap(), f["claim"].as_str().unwrap()).unwrap();
    assert_eq!(grant.id(), f["grant"]["id"]);
    assert_eq!(grant.secret(), &seed(&f["grant"]));
    assert!(den_assistant::open_claim(
        &secret,
        "00000000000000000000000000000000",
        f["claim"].as_str().unwrap()
    )
    .is_err());
}

#[tokio::test]
async fn a_change_is_sealed_to_the_library_and_a_device_accepts_it() {
    let (edge, log) = stub_edge(dropbox_answer(), queued()).await;
    let s = granted(&edge);
    let listed = s.rpc("tools/list", json!({})).await;
    let names: Vec<&str> =
        listed["result"]["tools"].as_array().unwrap().iter().map(|t| t["name"].as_str().unwrap()).collect();
    assert_eq!(
        &names[9..],
        [
            "den_watchlist_add",
            "den_watchlist_remove",
            "den_mark_seen",
            "den_rate",
            "den_play_on_tv",
            "den_play_trailer",
            "den_tv_status",
            "den_play_status"
        ],
        "the write tools follow the nine read ones"
    );
    for tool in &listed["result"]["tools"].as_array().unwrap()[9..13] {
        assert_eq!(tool["annotations"]["readOnlyHint"], false);
        assert_eq!(tool["annotations"]["idempotentHint"], true);
        assert_eq!(tool["annotations"]["destructiveHint"], tool["name"] == "den_watchlist_remove", "{tool}");
        assert!(tool["description"].as_str().unwrap().len() < 800, "{}", tool["name"]);
    }

    let cases = [
        (
            "den_watchlist_add",
            json!({ "type": "movie", "id": 550 }),
            "watchlist_add",
            json!({ "title": { "type": "movie", "id": 550 } }),
        ),
        (
            "den_watchlist_remove",
            json!({ "type": "series", "id": 1399 }),
            "watchlist_remove",
            json!({ "title": { "type": "tv", "id": 1399 } }),
        ),
        (
            "den_mark_seen",
            json!({ "type": "series", "id": 1399, "season": 1, "episode": 2 }),
            "seen",
            json!({ "title": { "type": "tv", "id": 1399 }, "season": 1, "episode": 2, "value": true }),
        ),
        (
            "den_mark_seen",
            json!({ "type": "movie", "id": 550, "value": false }),
            "seen",
            json!({ "title": { "type": "movie", "id": 550 }, "value": false }),
        ),
        (
            "den_rate",
            json!({ "type": "movie", "id": 550, "value": "love" }),
            "rate",
            json!({ "title": { "type": "movie", "id": 550 }, "value": "love" }),
        ),
        (
            "den_rate",
            json!({ "type": "movie", "id": 550, "value": null }),
            "rate",
            json!({ "title": { "type": "movie", "id": 550 }, "value": null }),
        ),
    ];
    for (n, (tool, arguments, op, args)) in cases.into_iter().enumerate() {
        let answer = s.tool(tool, arguments).await.unwrap();
        assert_eq!(answer["queued"], true, "{tool}");
        assert!(answer["note"].as_str().unwrap().contains("next time a TV or Den Web is open"));
        let accepted = device_accepts(&sealed_of(&log, n));
        assert_eq!((accepted.op.as_str(), &accepted.args), (op, &args), "{tool}");
        assert_eq!(accepted.id, answer["id"].as_str().unwrap(), "the answer names the request");
        assert_eq!(accepted.grant, fixed()["grant"]["id"].as_str().unwrap());
    }

    // Every call to den-edge carried the caller's own token, and the drop-box key was asked for once.
    let calls = log.lock().unwrap().clone();
    assert!(calls.iter().all(|c| c.2 == s.bearer), "den-edge is called as the caller");
    assert_eq!(calls.iter().filter(|c| c.0 == "GET" && c.1 == "/assistant/dropbox").count(), 1);
    assert_eq!(calls.iter().filter(|c| c.0 == "POST" && c.1 == "/assistant/append").count(), 6);
    // Each request has an id of its own.
    let mut ids: Vec<String> = (0..6).map(|n| device_accepts(&sealed_of(&log, n)).id).collect();
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), 6);
}

#[tokio::test]
async fn without_the_key_no_write_tool_exists() {
    let s = Server::new().await;
    let listed = s.rpc("tools/list", json!({})).await;
    assert_eq!(listed["result"]["tools"].as_array().unwrap().len(), 9);
    let called = s
        .rpc(
            "tools/call",
            json!({ "name": "den_rate", "arguments": { "type": "movie", "id": 1, "value": "like" } }),
        )
        .await;
    assert_eq!(called["error"]["code"], crate::mcp::INVALID_PARAMS);
    let (_, _, metadata) = s.send("GET", "/.well-known/oauth-protected-resource", "", &[]).await;
    assert!(metadata.contains(r#""scopes_supported":["den:search"]"#), "{metadata}");
    // And with the key, the scope is offered.
    let (edge, _) = stub_edge(dropbox_answer(), queued()).await;
    let (_, _, metadata) = granted(&edge).send("GET", "/.well-known/oauth-protected-resource", "", &[]).await;
    assert!(
        metadata.contains(r#""scopes_supported":["den:search","den:library.write","den:library.read"]"#),
        "{metadata}"
    );
}

#[tokio::test]
async fn a_connection_that_cannot_write_is_told_to_reconnect_and_den_edge_is_not_called() {
    let f = fixed();
    let claim = f["claim"].as_str().unwrap();
    let (edge, log) = stub_edge(dropbox_answer(), queued()).await;
    let search_only = write_server(&edge, "den:search", Some(claim));
    let no_claim = write_server(&edge, "den:search den:library.write", None);
    // A claim bound to another session, and one that is not a claim at all.
    let mut other = write_server(&edge, "den:search den:library.write", Some(claim));
    let mut c = claims(unix_now());
    c["scope"] = "den:search den:library.write".into();
    c["dw"] = claim.into();
    c["sub"] = "someone-else".into();
    other.bearer = format!("Bearer {}", token(&key(), &c));
    let garbage = write_server(&edge, "den:search den:library.write", Some("AAAA"));
    for s in [search_only, no_claim, other, garbage] {
        let listed = s.rpc("tools/list", json!({})).await;
        assert_eq!(listed["result"]["tools"].as_array().unwrap().len(), 9, "no write tool is listed");
        let error = s.tool("den_watchlist_add", json!({ "type": "movie", "id": 550 })).await.unwrap_err();
        assert_eq!(error, "This connection can't change your library — reconnect and allow changes.");
    }
    assert!(log.lock().unwrap().is_empty(), "nothing was asked of den-edge");
}

#[tokio::test]
async fn what_den_edge_refuses_is_said_in_plain_words() {
    let refusals = [
        (dropbox_answer(), (409, json!({ "error": "queue_full" })), "200 changes"),
        (dropbox_answer(), (429, json!({ "error": "rate_limited" })), "Too many changes"),
        (dropbox_answer(), (401, json!({ "error": "invalid_token" })), "reconnect Den"),
        (dropbox_answer(), (403, json!({ "error": "insufficient_scope" })), "reconnect and allow changes"),
        (dropbox_answer(), (500, json!({ "error": "oops" })), "try again later"),
        ((404, json!({ "error": "no_dropbox" })), queued(), "open Den on the TV"),
        ((401, json!({ "error": "invalid_token" })), queued(), "reconnect Den"),
        // A drop-box key that is not the length it says, or not the id it names, is not used.
        (
            (200, json!({ "library": fixed()["library"], "pk": "AAAA", "kid": "x" })),
            queued(),
            "try again later",
        ),
        (
            (
                200,
                json!({ "library": fixed()["library"], "pk": fixed()["dropbox"]["public"], "kid": "0".repeat(32) }),
            ),
            queued(),
            "try again later",
        ),
    ];
    for (dropbox, append, said) in refusals {
        let (edge, _) = stub_edge(dropbox, append).await;
        let error = granted(&edge)
            .tool("den_watchlist_add", json!({ "type": "movie", "id": 550 }))
            .await
            .unwrap_err();
        assert!(error.contains(said), "{error} should say {said}");
    }
    // An unreachable den-edge.
    let error = granted("http://127.0.0.1:1")
        .tool("den_watchlist_add", json!({ "type": "movie", "id": 550 }))
        .await
        .unwrap_err();
    assert!(error.contains("could not reach"), "{error}");
}

#[tokio::test]
async fn arguments_are_checked_before_anything_is_sealed() {
    let (edge, log) = stub_edge(dropbox_answer(), queued()).await;
    let s = granted(&edge);
    let bad = [
        ("den_mark_seen", json!({ "type": "movie", "id": 550, "season": 1 }), "for series"),
        ("den_mark_seen", json!({ "type": "series", "id": 1399, "episode": 2 }), "needs its season"),
        ("den_mark_seen", json!({ "type": "series", "id": 1399, "season": 1, "episode": 100000 }), "episode"),
        ("den_mark_seen", json!({ "type": "series", "id": 1399, "value": "yes" }), "true (seen) or false"),
        ("den_rate", json!({ "type": "movie", "id": 550 }), "dislike, like or love"),
        ("den_rate", json!({ "type": "movie", "id": 550, "value": "meh" }), "dislike, like or love"),
        ("den_watchlist_add", json!({ "type": "show", "id": 550 }), "{type: movie|series, id}"),
        ("den_watchlist_add", json!({ "type": "movie" }), "{type: movie|series, id}"),
    ];
    for (tool, arguments, said) in bad {
        let error = s.tool(tool, arguments).await.unwrap_err();
        assert!(error.contains(said), "{tool}: {error}");
    }
    assert!(log.lock().unwrap().is_empty());
}

// ---- library reads (den-spec wire/assistant-v1.md §15)

fn projection_answer() -> (u16, Value) {
    let f = fixed();
    (
        200,
        json!({ "library": f["library"], "grant": f["grant"]["id"], "set": f["read"]["projection"]["set"],
                "parts": f["read"]["projection"]["parts"], "storedAt": 1_790_000_001_000u64 }),
    )
}

/// A server with den-mcp's token key, calling `edge` and the stub atlas; its bearer is a token for the vectors'
/// session with `scope` and, when given, the vectors' `dr`.
async fn read_server(edge: &str, scope: &str, dr: Option<&str>) -> Server {
    let (atlas, asked) = stub_atlas().await;
    let f = fixed();
    let cfg = crate::config::Config {
        write: Some(crate::config::Write {
            key: seed(&f["mcp"]),
            edge: edge.to_owned(),
            tv_wait: std::time::Duration::from_millis(1500),
            result_wait: std::time::Duration::from_millis(6000),
        }),
        ..config(atlas)
    };
    let mut s = Server::with(cfg, asked);
    assert!(s.state.atlas.refresh_tmdb_kinds(None).await);
    let mut c = claims(unix_now());
    c["sub"] = f["sub"].clone();
    c["scope"] = scope.into();
    if let Some(dr) = dr {
        c["dr"] = dr.into();
    }
    s.bearer = format!("Bearer {}", token(&key(), &c));
    s
}

async fn reader(edge: &str) -> Server {
    read_server(edge, "den:search den:library.read", fixed()["read"]["claim"].as_str()).await
}

#[test]
fn the_vectors_read_claim_and_projection_open_only_for_their_own() {
    let f = fixed();
    let secret = seed(&f["mcp"]);
    let (sub, claim) = (f["sub"].as_str().unwrap(), f["read"]["claim"].as_str().unwrap());
    let read = den_assistant::open_read_claim(&secret, sub, claim).unwrap();
    assert_eq!(read.grant(), f["grant"]["id"]);
    assert_eq!(
        read.key().to_vec(),
        den_assistant::b64url_decode(f["read"]["readKey"].as_str().unwrap()).unwrap()
    );
    assert!(den_assistant::open_read_claim(&secret, "00000000000000000000000000000000", claim).is_err());
    assert!(
        den_assistant::open_read_claim(&secret, sub, f["claim"].as_str().unwrap()).is_err(),
        "dw is not dr"
    );

    let (library, grant) = (f["library"].as_str().unwrap(), f["grant"]["id"].as_str().unwrap());
    let projection = &f["read"]["projection"];
    let set = projection["set"].as_str().unwrap();
    let parts: Vec<String> =
        projection["parts"].as_array().unwrap().iter().map(|p| p.as_str().unwrap().to_owned()).collect();
    let key = read.key();
    let opened = den_assistant::open_projection(key, library, grant, set, &parts).unwrap();
    assert_eq!(opened, projection["view"]);
    let zeros = "0".repeat(32);
    assert!(den_assistant::open_projection(key, &zeros, grant, set, &parts).is_err(), "another library");
    assert!(den_assistant::open_projection(key, library, &zeros, set, &parts).is_err(), "another grant");
    assert!(den_assistant::open_projection(key, library, grant, &zeros, &parts).is_err(), "another publish");
    assert!(den_assistant::open_projection(&[0; 32], library, grant, set, &parts).is_err());
    assert!(den_assistant::open_projection(key, library, grant, set, &[]).is_err(), "no parts");
    let doubled = [parts.clone(), parts].concat();
    assert!(den_assistant::open_projection(key, library, grant, set, &doubled).is_err(), "an extra part");
}

#[tokio::test]
async fn a_large_library_is_read_whole_and_paged() {
    let f = fixed();
    let read = den_assistant::open_read_claim(
        &seed(&f["mcp"]),
        f["sub"].as_str().unwrap(),
        f["read"]["claim"].as_str().unwrap(),
    )
    .unwrap();
    // 60,000 plays of 3,000 films: a list far longer than any cap the earlier projection had, which must come
    // through whole and page to its last entry.
    let seen: Vec<Value> = (0..60_000u64)
        .map(|n| json!({ "title": { "type": "movie", "id": 1 + n % 3000 }, "at": 1_789_000_000_000u64 - n * 1000 }))
        .collect();
    let view = json!({ "v": 1, "library": f["library"], "grant": f["grant"]["id"], "at": 1_790_000_000_000u64,
                       "head": 1, "watchlist": [], "continue": [], "seen": seen });
    let sealed = den_assistant::seal_projection(read.key(), &view, &[9; 32]).unwrap();
    let answer = (
        200,
        json!({ "library": f["library"], "grant": f["grant"]["id"], "set": sealed.set, "parts": sealed.parts,
                "storedAt": 1u64 }),
    );
    let (edge, _) = stub_edge_with(dropbox_answer(), queued(), answer).await;
    let s = reader(&edge).await;
    let page = s.tool("den_history", json!({ "page": 590, "limit": 100 })).await.unwrap();
    assert_eq!((page["total"].clone(), page["more"].clone()), (json!(60_000), json!(true)));
    assert_eq!(page["results"].as_array().unwrap().len(), 100);
    let last = s.tool("den_history", json!({ "page": 599, "limit": 100 })).await.unwrap();
    assert_eq!((last["results"].as_array().unwrap().len(), last["more"].clone()), (100, json!(false)));
    let beyond = s.tool("den_history", json!({ "page": 600, "limit": 100 })).await.unwrap();
    assert_eq!((beyond["results"].as_array().unwrap().len(), beyond["more"].clone()), (0, json!(false)));
}

#[tokio::test]
async fn the_lists_are_named_through_atlas_dated_and_say_how_fresh_they_are() {
    let (edge, log) = stub_edge_with(dropbox_answer(), queued(), projection_answer()).await;
    let s = reader(&edge).await;
    let listed = s.rpc("tools/list", json!({})).await;
    let names: Vec<&str> =
        listed["result"]["tools"].as_array().unwrap().iter().map(|t| t["name"].as_str().unwrap()).collect();
    assert_eq!(
        &names[9..],
        ["den_watchlist", "den_continue_watching", "den_history", "den_ratings", "den_recommend"],
        "reads only"
    );
    for tool in &listed["result"]["tools"].as_array().unwrap()[9..] {
        assert_eq!(tool["annotations"]["readOnlyHint"], true);
        assert_eq!(tool["annotations"]["idempotentHint"], true);
    }

    let watchlist = s.tool("den_watchlist", json!({})).await.unwrap();
    assert_eq!(watchlist["as_of"], "2026-09-21T14:13:20Z");
    assert_eq!((watchlist["total"].clone(), watchlist["more"].clone()), (json!(1), json!(false)));
    let film = &watchlist["results"][0];
    assert_eq!(
        (film["type"].clone(), film["id"].clone(), film["title"].clone()),
        (json!("movie"), json!(550), json!("Fight Club"))
    );
    assert_eq!(film["year"], 1999);
    assert_eq!(film["url"], "https://den.example/movie/550-fight-club");
    assert_eq!(film["added"], "2026-09-21T04:13:20Z");
    let note = watchlist["note"].as_str().unwrap();
    assert!(note.contains("As of 2026-09-21T14:13:20Z") && note.contains("TV or Den Web"), "{note}");

    let next = s.tool("den_continue_watching", json!({})).await.unwrap();
    let results = next["results"].as_array().unwrap();
    assert_eq!(results.len(), 3);
    let show = &results[0];
    assert_eq!(
        (show["type"].clone(), show["id"].clone(), show["title"].clone()),
        (json!("series"), json!(1399), json!("Game of Thrones"))
    );
    assert_eq!(
        (show["action"].clone(), show["season"].clone(), show["episode"].clone(), show["fraction"].clone()),
        (json!("resume"), json!(1), json!(2), json!(0.5))
    );
    assert_eq!(results[1]["action"], "next");
    assert!(results[1].get("last_watched").is_none(), "no date, none given");
    assert_eq!(results[1]["indexed"], false, "a title atlas does not index says so");
    assert_eq!(results[2]["type"], "movie");

    let history = s.tool("den_history", json!({})).await.unwrap();
    let seen = history["results"].as_array().unwrap();
    assert_eq!(seen.len(), 4);
    assert_eq!((seen[0]["season"].clone(), seen[0]["episode"].clone()), (json!(1), json!(1)));
    assert!(seen[0]["watched"].as_str().unwrap().starts_with("2026-09-21T"));
    assert!(seen[3].get("watched").is_none(), "untimed last");

    // Titles are asked of atlas once each however many lists name them, and the projection is the caller's own.
    let asked = s.asked.lock().unwrap().clone();
    let by_title = |p: &str| asked.iter().filter(|a| a.as_str() == p).count();
    assert_eq!(by_title("/index/title/series/1399.json"), 1, "cached by the atlas client");
    assert!(log
        .lock()
        .unwrap()
        .iter()
        .all(|c| c.0 == "GET" && c.1 == "/assistant/projection" && c.2 == s.bearer));
}

#[tokio::test]
async fn history_is_filtered_and_paged_and_says_when_there_is_more() {
    let (edge, _) = stub_edge_with(dropbox_answer(), queued(), projection_answer()).await;
    let s = reader(&edge).await;
    let ids = |v: &Value| -> Vec<u64> {
        v["results"].as_array().unwrap().iter().map(|r| r["id"].as_u64().unwrap()).collect()
    };

    let first = s.tool("den_history", json!({ "limit": 1 })).await.unwrap();
    assert_eq!(
        (first["total"].clone(), first["more"].clone(), first["page"].clone()),
        (json!(4), json!(true), json!(0))
    );
    assert_eq!(ids(&first), [1396]);
    let last = s.tool("den_history", json!({ "limit": 1, "page": 3 })).await.unwrap();
    assert_eq!((ids(&last), last["more"].clone()), (vec![27205], json!(false)));

    let series = s.tool("den_history", json!({ "type": "series" })).await.unwrap();
    assert_eq!(ids(&series), [1396, 1399]);
    let films = s.tool("den_history", json!({ "type": "movie" })).await.unwrap();
    assert_eq!(ids(&films), [603, 27205]);

    // 1789982000, 1789974800, 1789967600 s are 09:13, 07:13 and 05:13 UTC on 2026-09-21.
    let later = s.tool("den_history", json!({ "since": "2026-09-21T08:00:00Z" })).await.unwrap();
    assert_eq!(ids(&later), [1396]);
    assert!(later["note"].as_str().unwrap().contains("no date were left out"), "{}", later["note"]);
    let earlier = s.tool("den_history", json!({ "until": "2026-09-21T06:00:00Z" })).await.unwrap();
    assert_eq!(ids(&earlier), [603]);
    let day = s
        .tool("den_history", json!({ "since": "2026-09-21", "until": "2026-09-21T23:59:59Z" }))
        .await
        .unwrap();
    assert_eq!(ids(&day), [1396, 1399, 603]);
    assert_eq!(day["total"], 3);
}

#[tokio::test]
async fn bad_read_arguments_are_refused_before_den_edge_is_asked() {
    let (edge, log) = stub_edge_with(dropbox_answer(), queued(), projection_answer()).await;
    let s = reader(&edge).await;
    for (arguments, said) in [
        (json!({ "type": "show" }), "movie, series or all"),
        (json!({ "since": "yesterday" }), "UTC date"),
        (json!({ "since": "2026-09-22", "until": "2026-09-21" }), "since is after until"),
        (json!({ "page": -1 }), "page is 0 or more"),
        (json!({ "limit": 0 }), "limit 1 or more"),
    ] {
        let error = s.tool("den_history", arguments).await.unwrap_err();
        assert!(error.contains(said), "{error}");
    }
    assert!(log.lock().unwrap().is_empty());
}

#[tokio::test]
async fn a_connection_that_cannot_read_is_told_so_and_den_edge_is_not_called() {
    let f = fixed();
    let (edge, log) = stub_edge_with(dropbox_answer(), queued(), projection_answer()).await;
    let claim = f["read"]["claim"].as_str().unwrap();
    let no_scope = read_server(&edge, "den:search", Some(claim)).await;
    let no_claim = read_server(&edge, "den:search den:library.read", None).await;
    let garbage = read_server(&edge, "den:search den:library.read", Some("AAAA")).await;
    // A write claim is not a read claim, and a read claim is bound to its own session.
    let wrong_kind = read_server(&edge, "den:search den:library.read", f["claim"].as_str()).await;
    let mut other = read_server(&edge, "den:search den:library.read", Some(claim)).await;
    let mut c = claims(unix_now());
    c["scope"] = "den:search den:library.read".into();
    c["dr"] = claim.into();
    c["sub"] = "someone-else".into();
    other.bearer = format!("Bearer {}", token(&key(), &c));
    for s in [no_scope, no_claim, garbage, wrong_kind, other] {
        let listed = s.rpc("tools/list", json!({})).await;
        assert_eq!(listed["result"]["tools"].as_array().unwrap().len(), 9, "no read tool is listed");
        let error = s.tool("den_watchlist", json!({})).await.unwrap_err();
        assert!(error.contains("can't read your lists") && error.contains("allow reading"), "{error}");
    }
    assert!(log.lock().unwrap().is_empty());
}

#[tokio::test]
async fn what_den_edge_answers_instead_of_a_projection_is_said_in_plain_words() {
    let f = fixed();
    let (library, grant) = (&f["library"], &f["grant"]["id"]);
    let (set, parts) = (&f["read"]["projection"]["set"], &f["read"]["projection"]["parts"]);
    let answers = [
        ((404, json!({ "error": "no_projection" })), "hasn't shared your lists yet"),
        ((401, json!({ "error": "invalid_token" })), "reconnect Den"),
        ((403, json!({ "error": "insufficient_scope" })), "allow reading"),
        ((500, json!({ "error": "oops" })), "try again later"),
        // Someone else's grant, another library's projection, and bytes that do not open.
        (
            (200, json!({ "library": library, "grant": "0".repeat(32), "set": set, "parts": parts })),
            "allow reading",
        ),
        (
            (200, json!({ "library": "f".repeat(32), "grant": grant, "set": set, "parts": parts })),
            "could not read your lists",
        ),
        (
            (200, json!({ "library": library, "grant": grant, "set": "0".repeat(32), "parts": parts })),
            "could not read your lists",
        ),
        (
            (200, json!({ "library": library, "grant": grant, "set": set, "parts": ["AAAA"] })),
            "could not read your lists",
        ),
        ((200, json!({ "library": library })), "try again later"),
    ];
    for (projection, said) in answers {
        let (edge, _) = stub_edge_with(dropbox_answer(), queued(), projection).await;
        let error = reader(&edge).await.tool("den_continue_watching", json!({})).await.unwrap_err();
        assert!(error.contains(said), "{error} should say {said}");
    }
    let error = reader("http://127.0.0.1:1").await.tool("den_watchlist", json!({})).await.unwrap_err();
    assert!(error.contains("could not reach"), "{error}");
}

#[tokio::test]
async fn a_title_the_index_lacks_is_named_by_wikidata_where_atlas_has_the_name() {
    let s = Server::new().await;
    let named = s.tool("den_title", json!({ "type": "movie", "id": 646371 })).await.unwrap();
    assert_eq!(
        (
            named["indexed"].clone(),
            named["title"].clone(),
            named["year"].clone(),
            named["original_title"].clone(),
            named["name_source"].clone()
        ),
        (json!(false), json!("Diana's Wedding"), json!(2020), json!("Dianas bryllup"), json!("wikidata"))
    );
    assert!(named["url"].as_str().unwrap().starts_with("https://den.example/movie/646371-diana"));
    let note = named["note"].as_str().unwrap();
    assert!(note.contains("Wikidata (CC0)") && !note.contains("nothing on this title"), "{note}");
    assert!(named["attribution"].as_str().unwrap().contains("Wikidata (CC0)"));
    assert!(!named.to_string().contains("TMDB text"), "only the allowlisted names come through");
    // Year and original title only when known.
    let bare = s.tool("den_title", json!({ "type": "series", "id": 700000 })).await.unwrap();
    assert_eq!(
        (bare["title"].clone(), bare["name_source"].clone()),
        (json!("Obscure Show"), json!("wikidata"))
    );
    assert!(bare.get("year").is_none() && bare.get("original_title").is_none());
    // A name from another source, and a title nothing names, stay unnamed with the old wording.
    for (kind, id) in [("movie", 700001), ("movie", 1)] {
        let none = s.tool("den_title", json!({ "type": kind, "id": id })).await.unwrap();
        assert!(none.get("title").is_none() && none.get("name_source").is_none(), "{none}");
        assert_eq!(none["indexed"], false);
        assert!(none["note"].as_str().unwrap().contains("nothing on this title"));
    }

    // fetch quotes it, with its credit; one nothing names is still an error.
    let fetched = s.tool("fetch", json!({ "id": "movie:646371" })).await.unwrap();
    let text = fetched["text"].as_str().unwrap();
    for said in ["Diana's Wedding (2020), a film", "Dianas bryllup", "Wikidata (CC0)"] {
        assert!(text.contains(said), "{said}: {text}");
    }
    assert_eq!(fetched["metadata"]["source"], "Wikidata");
    assert!(fetched["url"].as_str().unwrap().contains("/movie/646371-"));
    assert!(s.tool("fetch", json!({ "id": "movie:1" })).await.is_err());
}

#[tokio::test]
async fn the_read_tools_name_a_title_the_index_lacks_from_wikidata() {
    let (s, _) = reader_of(json!({
        "watchlist": [
            { "title": { "type": "movie", "id": 646371 }, "addedAt": 1_789_900_000_000u64 },
            { "title": { "type": "tv", "id": 700000 }, "addedAt": 1_789_800_000_000u64 },
            { "title": { "type": "movie", "id": 700001 }, "addedAt": 1_789_700_000_000u64 },
        ],
        "continue": [], "seen": [], "rated": [],
        "hide": { "minYear": null, "genres": [], "languages": [], "anime": false },
    }))
    .await;
    let answer = s.tool("den_watchlist", json!({})).await.unwrap();
    let results = answer["results"].as_array().unwrap();
    assert_eq!(
        (results[0]["title"].clone(), results[0]["year"].clone()),
        (json!("Diana's Wedding"), json!(2020))
    );
    assert_eq!(
        (results[0]["name_source"].clone(), results[0]["indexed"].clone()),
        (json!("wikidata"), json!(false))
    );
    assert_eq!(results[0]["original_title"], "Dianas bryllup");
    assert_eq!(results[1]["title"], "Obscure Show");
    assert!(results[2].get("title").is_none() && results[2].get("name_source").is_none());
    assert!(answer["note"].as_str().unwrap().contains("Wikidata (CC0)"));
    assert!(!answer.to_string().contains("TMDB text") && !answer.to_string().contains("Someone Else"));
}

#[tokio::test]
async fn calls_at_once_share_one_open_and_the_next_calls_reuse_it() {
    let (edge, log) = stub_edge_with(dropbox_answer(), queued(), projection_answer()).await;
    let s = reader(&edge).await;
    let opens = || log.lock().unwrap().iter().filter(|c| c.1 == "/assistant/projection").count();
    // The three tools called together, as an assistant does, ask den-edge once.
    let (a, b, c) = tokio::join!(
        s.tool("den_watchlist", json!({})),
        s.tool("den_continue_watching", json!({})),
        s.tool("den_history", json!({})),
    );
    let (a, b, c) = (a.unwrap(), b.unwrap(), c.unwrap());
    assert_eq!((a["total"].clone(), b["total"].clone(), c["total"].clone()), (json!(1), json!(3), json!(4)));
    assert_eq!(opens(), 1, "one open for calls at once");
    // And a call a moment later shares it, with the same freshness.
    let again = s.tool("den_history", json!({ "limit": 1 })).await.unwrap();
    assert_eq!((opens(), again["as_of"].clone()), (1, a["as_of"].clone()));
}

/// The bodies atlas was sent `POST /recommend`, in order.
fn recommend_bodies(s: &Server) -> Vec<Value> {
    s.asked
        .lock()
        .unwrap()
        .iter()
        .filter_map(|a| a.strip_prefix("BODY "))
        .map(|b| serde_json::from_str(b).unwrap())
        .collect()
}

/// A recommendation body's titles as `type:id`, sorted, and its library weights by `type:id`.
fn refs(list: &Value) -> Vec<String> {
    let mut refs: Vec<String> = list
        .as_array()
        .unwrap()
        .iter()
        .map(|t| format!("{}:{}", t["type"].as_str().unwrap(), t["id"]))
        .collect();
    refs.sort();
    refs
}

#[tokio::test]
async fn what_to_watch_is_ranked_by_atlas_against_the_lists_and_names_the_page() {
    let (edge, _) = stub_edge_with(dropbox_answer(), queued(), projection_answer()).await;
    let s = reader(&edge).await;
    let answer = s.tool("den_recommend", json!({ "limit": 2 })).await.unwrap();
    let results = answer["results"].as_array().unwrap();
    assert_eq!(results.len(), 2);
    let film = &results[0];
    assert_eq!(
        (film["type"].clone(), film["id"].clone(), film["title"].clone()),
        (json!("movie"), json!(550), json!("Fight Club"))
    );
    assert_eq!(film["url"], "https://den.example/movie/550-fight-club");
    assert_eq!(film["why"], "Similar to what you've watched", "Den's own words for atlas's reason");
    assert_eq!(results[1]["title"], "Game of Thrones");
    assert!(results[1].get("why").is_none(), "a reason that weighs ratings or popularity is not given");
    // None of atlas's scoring terms, nor an id or image from outside Den, reaches the model.
    let text = answer.to_string();
    for leaked in ["score", "fit\"", "imdbId", "tt0137523", "posterPath", "quality", "buzz", "/p.jpg"] {
        assert!(!text.contains(leaked), "{leaked} reached the answer: {text}");
    }
    assert_eq!(
        (answer["more"].clone(), answer["page"].clone(), answer["as_of"].clone()),
        (json!(true), json!(0), json!("2026-09-21T14:13:20Z"))
    );
    let note = answer["note"].as_str().unwrap();
    assert!(note.contains("As of") || note.contains("as of 2026-09-21T14:13:20Z"), "{note}");
    assert!(note.contains("Not for me"), "{note}");

    // The request is Den Web's: weights from what was watched (1) and watchlisted (0.6), every title held as owned.
    let bodies = recommend_bodies(&s);
    assert_eq!(bodies.len(), 1);
    let body = &bodies[0];
    assert_eq!(
        (body["version"].clone(), body["surface"].clone(), body["limit"].clone()),
        (json!(1), json!("home"), json!(3))
    );
    assert!(body["now"].as_str().unwrap().ends_with('Z'));
    assert!(body.get("fresh").is_none() && body.get("candidates").is_none());
    // The household's own hide rules, as Den Web sends them.
    assert_eq!(
        body["hide"],
        json!({ "minYear": 1970, "genres": [27, 16], "languages": ["tr"], "anime": true })
    );
    let held = ["movie:550", "movie:603", "movie:680", "movie:27205", "series:1396", "series:1399"];
    assert_eq!(refs(&body["owned"]), {
        let mut h = held.map(String::from).to_vec();
        h.sort();
        h
    });
    let weight = |key: &str| {
        body["library"]
            .as_array()
            .unwrap()
            .iter()
            .find(|t| format!("{}:{}", t["type"].as_str().unwrap(), t["id"]) == key)
            .and_then(|t| t["weight"].as_f64())
    };
    assert_eq!(weight("movie:550"), Some(0.6), "watchlisted");
    assert_eq!(weight("series:1396"), Some(1.0), "watched");
    assert_eq!(weight("movie:680"), Some(1.0), "part-watched");
    assert_eq!(weight("movie:603"), Some(2.0), "watched and loved: 1 + 1");
    assert_eq!(weight("series:1399"), Some(-1.5), "watched but Not for me counts against, outright");
    assert!(body["library"].as_array().unwrap().iter().all(|t| t["at"].as_u64().is_some()));
    // Taste is the recent library (180 days, as Den Web has it): a play with no date is held but says nothing now.
    let dated = ["movie:550", "movie:603", "movie:680", "series:1396", "series:1399"];
    let still_recent = unix_now() * 1000 <= 1_789_982_000_000 + 180 * 86_400_000;
    assert_eq!(refs(&body["library"]).len(), if still_recent { dated.len() } else { 6 });
    assert!(dated.iter().all(|d| refs(&body["library"]).contains(&d.to_string())));
}

#[tokio::test]
async fn the_watchlist_is_left_out_unless_asked_for_and_the_type_picks_the_surface() {
    let (edge, _) = stub_edge_with(dropbox_answer(), queued(), projection_answer()).await;
    let s = reader(&edge).await;
    let answer = s
        .tool("den_recommend", json!({ "include_watchlist": true, "type": "series", "limit": 1 }))
        .await
        .unwrap();
    assert_eq!(answer["results"][0]["on_watchlist"], true, "{answer}");
    let body = &recommend_bodies(&s)[0];
    assert_eq!(body["surface"], "series");
    assert_eq!(
        refs(&body["owned"]),
        ["movie:27205", "movie:603", "movie:680", "series:1396", "series:1399"],
        "the watchlist may be shown"
    );
    assert!(refs(&body["library"]).len() >= 5, "but it still says what the household likes");

    s.tool("den_recommend", json!({ "type": "movie" })).await.unwrap();
    assert_eq!(recommend_bodies(&s)[1]["surface"], "movies");
    assert_eq!(recommend_bodies(&s)[1]["owned"].as_array().unwrap().len(), 6);
    let error = s.tool("den_recommend", json!({ "include_watchlist": "yes" })).await.unwrap_err();
    assert!(error.contains("include_watchlist"), "{error}");
    let error = s.tool("den_recommend", json!({ "type": "show" })).await.unwrap_err();
    assert!(error.contains("movie, series or all"), "{error}");
}

#[tokio::test]
async fn recommendations_page_over_atlas_s_ranking() {
    let (edge, _) = stub_edge_with(dropbox_answer(), queued(), projection_answer()).await;
    let s = reader(&edge).await;
    let ids = |v: &Value| -> Vec<u64> {
        v["results"].as_array().unwrap().iter().map(|r| r["id"].as_u64().unwrap()).collect()
    };
    // Page 1 of 2: atlas is asked for the page and one more, so a next page is known.
    let page = s.tool("den_recommend", json!({ "page": 1, "limit": 2 })).await.unwrap();
    assert_eq!(recommend_bodies(&s)[0]["limit"], 5);
    assert_eq!(
        (ids(&page), page["more"].clone(), page["page"].clone()),
        (vec![5002, 5003], json!(true), json!(1))
    );
    // A page that takes the whole ranking has no more.
    let all = s.tool("den_recommend", json!({ "limit": 100 })).await.unwrap();
    assert_eq!(all["results"].as_array().unwrap().len(), 40);
    assert_eq!(all["more"], false);
    assert_eq!(recommend_bodies(&s)[1]["limit"], 101);
    // Atlas ranks at most 300: past them there is nothing to ask.
    let beyond = s.tool("den_recommend", json!({ "page": 150, "limit": 2 })).await.unwrap();
    assert_eq!((beyond["results"].as_array().unwrap().len(), beyond["more"].clone()), (0, json!(false)));
    assert!(beyond["note"].as_str().unwrap().contains("300"));
    assert_eq!(recommend_bodies(&s).len(), 2, "no question was asked");
    // Only the page's titles were named.
    let asked = s.asked.lock().unwrap().iter().filter(|a| a.starts_with("/index/title/")).count();
    assert!(asked <= 2 + 40, "{asked}");
}

#[tokio::test]
async fn rating_is_described_in_the_words_the_ui_uses() {
    let (edge, _) = stub_edge_with(dropbox_answer(), queued(), projection_answer()).await;
    let s = granted(&edge);
    let listed = s.rpc("tools/list", json!({})).await;
    let rate = listed["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["name"] == "den_rate")
        .unwrap()
        .clone();
    let description = rate["description"].as_str().unwrap();
    for said in ["Not for me", "not interested", "stop suggesting", "dislike"] {
        assert!(description.contains(said), "{said}: {description}");
    }
    assert!(rate["inputSchema"]["properties"]["value"]["description"]
        .as_str()
        .unwrap()
        .contains("Not for me"));
    assert!(description.len() < 800);
}

#[tokio::test]
async fn ratings_are_listed_by_rating_and_say_not_for_me() {
    let (edge, _) = stub_edge_with(dropbox_answer(), queued(), projection_answer()).await;
    let s = reader(&edge).await;
    let ids = |v: &Value| -> Vec<u64> {
        v["results"].as_array().unwrap().iter().map(|r| r["id"].as_u64().unwrap()).collect()
    };
    let all = s.tool("den_ratings", json!({})).await.unwrap();
    assert_eq!(
        (ids(&all), all["total"].clone(), all["as_of"].clone()),
        (vec![1399, 603, 27205], json!(3), json!("2026-09-21T14:13:20Z"))
    );
    let first = &all["results"][0];
    assert_eq!(
        (first["reaction"].clone(), first["not_for_me"].clone(), first["title"].clone()),
        (json!("dislike"), json!(true), json!("Game of Thrones"))
    );
    assert_eq!(first["rated_at"], "2026-09-21T10:13:20Z");
    assert!(all["results"][2].get("rated_at").is_none(), "an import's rating has no time");
    assert!(all["results"][1].get("not_for_me").is_none());

    let loved = s.tool("den_ratings", json!({ "value": "love" })).await.unwrap();
    assert_eq!((ids(&loved), loved["results"][0]["reaction"].clone()), (vec![603], json!("love")));
    for alias in ["dislike", "not_for_me"] {
        let disliked = s.tool("den_ratings", json!({ "value": alias })).await.unwrap();
        assert_eq!(ids(&disliked), [1399], "{alias}");
    }
    assert_eq!(ids(&s.tool("den_ratings", json!({ "type": "movie" })).await.unwrap()), [603, 27205]);
    let paged = s.tool("den_ratings", json!({ "limit": 1, "page": 1 })).await.unwrap();
    assert_eq!((ids(&paged), paged["more"].clone()), (vec![603], json!(true)));
    let error = s.tool("den_ratings", json!({ "value": "meh" })).await.unwrap_err();
    assert!(error.contains("Not for me"), "{error}");
}

/// A server whose projection is this view's, sealed as a device would.
async fn reader_of(view: Value) -> (Server, EdgeLog) {
    let f = fixed();
    let read = den_assistant::open_read_claim(
        &seed(&f["mcp"]),
        f["sub"].as_str().unwrap(),
        f["read"]["claim"].as_str().unwrap(),
    )
    .unwrap();
    let mut view = view;
    view["v"] = json!(1);
    view["library"] = f["library"].clone();
    view["grant"] = f["grant"]["id"].clone();
    view["at"] = json!(1_790_000_000_000u64);
    view["head"] = json!(1);
    let sealed = den_assistant::seal_projection(read.key(), &view, &[3; 32]).unwrap();
    let answer = (
        200,
        json!({ "library": f["library"], "grant": f["grant"]["id"], "set": sealed.set, "parts": sealed.parts,
                "storedAt": 1u64 }),
    );
    let (edge, log) = stub_edge_with(dropbox_answer(), queued(), answer).await;
    (reader(&edge).await, log)
}

#[tokio::test]
async fn a_rating_alone_shapes_the_ranking_and_a_dislike_is_never_shown() {
    let (s, _) = reader_of(json!({
        "watchlist": [], "continue": [], "seen": [],
        "rated": [
            { "title": { "type": "tv", "id": 5 }, "value": "dislike", "at": 1_789_900_000_000u64 },
            { "title": { "type": "movie", "id": 6 }, "value": "like", "at": 1_789_900_000_000u64 },
            { "title": { "type": "movie", "id": 7 }, "value": "love", "at": null },
        ],
        "hide": { "minYear": null, "genres": [], "languages": [], "anime": false },
    }))
    .await;
    s.tool("den_recommend", json!({})).await.unwrap();
    s.tool("den_recommend", json!({ "include_watchlist": true })).await.unwrap();
    let bodies = recommend_bodies(&s);
    for body in &bodies {
        // A rated title is a verdict: held, even with the watchlist allowed.
        assert_eq!(refs(&body["owned"]), ["movie:6", "movie:7", "series:5"]);
        assert_eq!(body["hide"], json!({ "minYear": null, "genres": [], "languages": [], "anime": false }));
    }
    let weight = |key: &str| {
        bodies[0]["library"]
            .as_array()
            .unwrap()
            .iter()
            .find(|t| format!("{}:{}", t["type"].as_str().unwrap(), t["id"]) == key)
            .and_then(|t| t["weight"].as_f64())
    };
    assert_eq!(weight("series:5"), Some(-1.5), "Not for me");
    assert_eq!(weight("movie:6"), Some(0.5), "liked, never watched");
    // An untimed love says nothing of now while there is anything recent.
    assert_eq!(weight("movie:7"), None);
}

/// A server whose token may write, calling an edge with these answers.
async fn tv_server(answers: EdgeAnswers) -> (Server, EdgeLog) {
    let (edge, log) = stub_edge_all(answers).await;
    (granted(&edge), log)
}

fn tv_answers() -> EdgeAnswers {
    EdgeAnswers {
        dropbox: dropbox_answer(),
        append: (200, json!({ "seq": 7, "queued": 1 })),
        projection: (404, json!({ "error": "no_projection" })),
        tv: (200, json!({ "online": true, "lastSeenAt": 1_790_000_000_000u64 })),
        requests: vec![(200, json!({ "state": "queued" })), (200, json!({ "state": "taken" }))],
        results: vec![],
    }
}

fn append_bodies(log: &EdgeLog) -> Vec<Value> {
    log.lock()
        .unwrap()
        .iter()
        .filter(|c| c.1 == "/assistant/append")
        .map(|c| serde_json::from_str(&c.3).unwrap())
        .collect()
}

#[tokio::test]
async fn a_play_goes_to_the_tv_queue_and_says_when_the_tv_took_it() {
    use den_assistant::Queue;
    let (s, log) = tv_server(tv_answers()).await;
    let answer = s
        .tool("den_play_on_tv", json!({ "type": "series", "id": 1399, "season": 1, "episode": 2 }))
        .await
        .unwrap();
    assert_eq!((answer["queued"].clone(), answer["state"].clone()), (json!(true), json!("taken")));
    let note = answer["note"].as_str().unwrap();
    assert!(note.contains("The TV picked it up") && note.contains("playing on my TV"), "{note}");

    // The TV is asked first; then the request goes to the TV queue and is watched until taken.
    let calls: Vec<String> = log.lock().unwrap().iter().map(|c| format!("{} {}", c.0, c.1)).collect();
    assert_eq!(
        calls,
        [
            "GET /assistant/tv",
            "GET /assistant/dropbox",
            "POST /assistant/append",
            "GET /assistant/request/7?queue=tv",
            "GET /assistant/request/7?queue=tv"
        ]
    );
    let body = &append_bodies(&log)[0];
    assert_eq!(body["queue"], "tv");
    // What a device drains from the TV queue is a play of that episode; from the library queue it is refused.
    let sealed = body["sealed"].as_str().unwrap();
    let accepted = device_accepts_from(sealed, Queue::Tv);
    assert_eq!(accepted.op, "play");
    assert_eq!(accepted.args, json!({ "title": { "type": "tv", "id": 1399 }, "season": 1, "episode": 2 }));
    assert_eq!(accepted.id, answer["id"].as_str().unwrap());
    let f = fixed();
    let public: [u8; 32] =
        den_assistant::b64url_decode(f["grant"]["public"].as_str().unwrap()).unwrap().try_into().unwrap();
    let grants = std::collections::BTreeMap::from([(
        f["grant"]["id"].as_str().unwrap().to_owned(),
        den_assistant::Grant { public, ops: vec![], cap: 100, revoked: false, expires: u64::MAX, play: true },
    )]);
    let now = unix_now() * 1000;
    assert_eq!(
        den_assistant::check_queue(
            &[seed(&f["dropbox"])],
            f["library"].as_str().unwrap(),
            sealed,
            &grants,
            &Default::default(),
            now,
            Queue::Library,
            None
        ),
        Err(den_assistant::Reject::WrongQueue)
    );

    // A trailer: only the title, the same queue.
    let trailer =
        s.tool("den_play_trailer", json!({ "type": "movie", "id": 550, "season": 3 })).await.unwrap();
    assert_eq!(trailer["queued"], true);
    let body = &append_bodies(&log)[1];
    assert_eq!(body["queue"], "tv");
    let accepted = device_accepts_from(body["sealed"].as_str().unwrap(), Queue::Tv);
    assert_eq!(
        (accepted.op.as_str(), accepted.args),
        ("play_trailer", json!({ "title": { "type": "movie", "id": 550 } }))
    );
}

#[tokio::test]
async fn a_play_with_the_tv_off_queues_nothing_and_one_not_yet_taken_says_so() {
    let mut off = tv_answers();
    off.tv = (200, json!({ "online": false, "lastSeenAt": null }));
    let (s, log) = tv_server(off).await;
    let error = s.tool("den_play_on_tv", json!({ "type": "movie", "id": 550 })).await.unwrap_err();
    assert!(error.contains("Open Den on the TV first") && error.contains("Nothing was sent"), "{error}");
    let calls: Vec<String> = log.lock().unwrap().iter().map(|c| c.1.clone()).collect();
    assert_eq!(calls, ["/assistant/tv"], "no key was fetched and nothing queued");

    let mut slow = tv_answers();
    slow.requests = vec![(200, json!({ "state": "queued" }))];
    let (s, _) = tv_server(slow).await;
    let started = std::time::Instant::now();
    let answer = s.tool("den_play_on_tv", json!({ "type": "movie", "id": 550 })).await.unwrap();
    assert_eq!(answer["state"], "queued");
    assert!(answer["note"].as_str().unwrap().contains("has not picked it up yet"));
    assert!(started.elapsed() < std::time::Duration::from_secs(4), "the wait is short");
}

#[tokio::test]
async fn the_tv_status_and_what_den_edge_refuses_are_said_in_plain_words() {
    let (s, _) = tv_server(tv_answers()).await;
    let status = s.tool("den_tv_status", json!({})).await.unwrap();
    assert_eq!(
        (status["online"].clone(), status["wakeable"].clone(), status["last_seen_at"].clone()),
        (json!(true), json!(false), json!("2026-09-21T14:13:20Z"))
    );
    let mut off = tv_answers();
    off.tv = (200, json!({ "online": false, "lastSeenAt": null }));
    let (s, _) = tv_server(off).await;
    let status = s.tool("den_tv_status", json!({})).await.unwrap();
    assert_eq!(
        (status["online"].clone(), status["wakeable"].clone(), status["last_seen_at"].clone()),
        (json!(false), json!(false), Value::Null)
    );
    assert!(status["note"].as_str().unwrap().contains("No TV has Den open"));

    for (change, said) in [
        ((409, json!({ "error": "queue_full" })), "several requests waiting"),
        ((429, json!({ "error": "rate_limited" })), "Too many play requests"),
        ((403, json!({ "error": "insufficient_scope" })), "reconnect and allow changes"),
        ((401, json!({ "error": "invalid_token" })), "reconnect Den"),
    ] {
        let mut answers = tv_answers();
        answers.append = change;
        let (s, _) = tv_server(answers).await;
        let error = s.tool("den_play_on_tv", json!({ "type": "movie", "id": 550 })).await.unwrap_err();
        assert!(error.contains(said), "{error} should say {said}");
    }
    let mut broken = tv_answers();
    broken.tv = (403, json!({ "error": "insufficient_scope" }));
    let (s, _) = tv_server(broken).await;
    assert!(s.tool("den_tv_status", json!({})).await.unwrap_err().contains("can't play on the TV"));
}

/// Two TVs' lanes (den-spec §16 *TV lanes*): the living room awake, the bedroom as asked.
const LIVING: &str = "0123456789abcdef0123456789abcdef";
const BEDROOM: &str = "fedcba9876543210fedcba9876543210";

fn two_tvs(bedroom_awake: bool) -> (u16, Value) {
    (
        200,
        json!({ "online": true, "lastSeenAt": 1_790_000_000_000u64, "tvs": [
            { "tv": LIVING, "name": "Living room", "online": true, "lastSeenAt": 1_790_000_000_000u64 },
            { "tv": BEDROOM, "name": "Bedroom", "online": bedroom_awake, "lastSeenAt": 1_789_000_000_000u64 },
        ] }),
    )
}

#[tokio::test]
async fn a_play_goes_to_the_lane_of_the_tv_meant() {
    // One TV awake: the play goes to its lane without asking, and is watched there.
    let mut answers = tv_answers();
    answers.tv = two_tvs(false);
    let (s, log) = tv_server(answers).await;
    let answer = s.tool("den_play_on_tv", json!({ "type": "movie", "id": 550 })).await.unwrap();
    assert_eq!((answer["state"].clone(), answer["tv"].clone()), (json!("taken"), json!("Living room")));
    assert_eq!(
        append_bodies(&log)[0],
        json!({ "sealed": append_bodies(&log)[0]["sealed"], "queue": "tv", "tv": LIVING })
    );
    let last = log.lock().unwrap().last().unwrap().1.clone();
    assert_eq!(last, format!("/assistant/request/7?queue=tv&tv={LIVING}"));
    // A TV named that is off: said by name, nothing sent.
    let error =
        s.tool("den_play_on_tv", json!({ "type": "movie", "id": 550, "tv": "bedroom" })).await.unwrap_err();
    assert!(error.contains("Open Den on Bedroom first") && error.contains("Nothing was sent"), "{error}");
    // A name that is no TV: the TVs are named.
    let error =
        s.tool("den_play_trailer", json!({ "type": "movie", "id": 550, "tv": "Kitchen" })).await.unwrap_err();
    assert!(error.contains("no TV called Kitchen") && error.contains("Living room and Bedroom"), "{error}");
    assert!(s.tool("den_play_on_tv", json!({ "type": "movie", "id": 550, "tv": 2 })).await.is_err());
    assert_eq!(append_bodies(&log).len(), 1, "only the first was sent");

    // Two awake and none named: the answer asks which; named, it goes there.
    let mut answers = tv_answers();
    answers.tv = two_tvs(true);
    let (s, log) = tv_server(answers).await;
    let error = s.tool("den_play_on_tv", json!({ "type": "movie", "id": 550 })).await.unwrap_err();
    assert!(error.contains("Den can play on Living room and Bedroom") && error.contains("tv"), "{error}");
    assert!(append_bodies(&log).is_empty());
    let answer =
        s.tool("den_play_on_tv", json!({ "type": "movie", "id": 550, "tv": " BEDROOM " })).await.unwrap();
    assert_eq!(answer["tv"], "Bedroom");
    assert_eq!(append_bodies(&log)[0]["tv"], BEDROOM);

    // The status names every TV.
    let status = s.tool("den_tv_status", json!({})).await.unwrap();
    let tvs: Vec<(Value, Value)> = status["tvs"]
        .as_array()
        .unwrap()
        .iter()
        .map(|tv| (tv["name"].clone(), tv["online"].clone()))
        .collect();
    assert_eq!(tvs, [(json!("Living room"), json!(true)), (json!("Bedroom"), json!(true))]);
    assert!(status["note"].as_str().unwrap().contains("Living room and Bedroom"));
    assert_eq!(status["wakeable"], false, "old den-edge answers omit wakeable and stay compatible");
    assert!(status["tvs"].as_array().unwrap().iter().all(|tv| tv["wakeable"] == false));
}

#[tokio::test]
async fn a_wakeable_tv_is_a_target_without_being_online() {
    // One sleeping, registered TV: it is selected without a name, but remains honestly offline in status.
    let mut answers = tv_answers();
    answers.tv = (
        200,
        json!({ "online": false, "lastSeenAt": 1_780_000_000_000u64, "tvs": [
            { "tv": BEDROOM, "name": "Bedroom", "online": false, "wakeable": true,
              "lastSeenAt": 1_780_000_000_000u64 },
        ] }),
    );
    let (s, log) = tv_server(answers).await;
    let answer = s.tool("den_play_on_tv", json!({ "type": "movie", "id": 550 })).await.unwrap();
    assert_eq!((answer["state"].clone(), answer["tv"].clone()), (json!("taken"), json!("Bedroom")));
    assert_eq!(append_bodies(&log)[0]["tv"], BEDROOM);
    assert_eq!(log.lock().unwrap().last().unwrap().1, format!("/assistant/request/7?queue=tv&tv={BEDROOM}"));
    let status = s.tool("den_tv_status", json!({})).await.unwrap();
    assert_eq!((status["online"].clone(), status["wakeable"].clone()), (json!(false), json!(true)));
    assert_eq!(
        (status["tvs"][0]["online"].clone(), status["tvs"][0]["wakeable"].clone()),
        (json!(false), json!(true))
    );
    assert!(status["note"].as_str().unwrap().contains("registered to wake"));
}

#[tokio::test]
async fn several_online_or_wakeable_tvs_need_a_name() {
    let target_list = (
        200,
        json!({ "online": true, "lastSeenAt": 1_790_000_000_000u64, "tvs": [
            { "tv": LIVING, "name": "Living room", "online": true, "wakeable": true,
              "lastSeenAt": 1_790_000_000_000u64 },
            { "tv": BEDROOM, "name": "Bedroom", "online": false, "wakeable": true,
              "lastSeenAt": 1_789_000_000_000u64 },
        ] }),
    );

    // An open TV is not silently preferred over another valid, sleeping target.
    let mut answers = tv_answers();
    answers.tv = target_list.clone();
    let (s, log) = tv_server(answers).await;
    let error = s.tool("den_play_on_tv", json!({ "type": "movie", "id": 550 })).await.unwrap_err();
    assert!(error.contains("Den can play on Living room and Bedroom") && error.contains("tv"), "{error}");
    assert!(append_bodies(&log).is_empty());

    // Naming the sleeping target sends to its registered lane; wake/launch is not reported as playback success, only
    // as den-mcp's own `waking` (play-results-v1 §3).
    let mut answers = tv_answers();
    answers.tv = target_list;
    answers.requests = vec![(200, json!({ "state": "queued" }))];
    let (s, log) = tv_server(answers).await;
    let answer =
        s.tool("den_play_trailer", json!({ "type": "movie", "id": 550, "tv": " bedroom " })).await.unwrap();
    assert_eq!((answer["state"].clone(), answer["tv"].clone()), (json!("waking"), json!("Bedroom")));
    assert_eq!(answer["confirmed"], false);
    assert_eq!(append_bodies(&log)[0]["tv"], BEDROOM);
    let note = answer["note"].as_str().unwrap();
    assert!(note.contains("Waking Bedroom") && note.contains("den_play_status"), "{note}");
}

/// The living room's TV, awake and reporting play results (play-results-v1 §6).
fn reporting_tv() -> (u16, Value) {
    (
        200,
        json!({ "online": true, "lastSeenAt": 1_790_000_000_000u64, "tvs": [
            { "tv": LIVING, "name": "Living room", "online": true, "results": true,
              "lastSeenAt": 1_790_000_000_000u64 },
        ] }),
    )
}

#[tokio::test]
async fn a_tv_that_reports_results_confirms_playing_or_says_why_not() {
    // Preparing, then playing: confirmed, in the TV's own word.
    let mut answers = tv_answers();
    answers.tv = reporting_tv();
    answers.results = vec![
        vec![json!({ "at": 1, "state": "preparing", "v": 1 })],
        vec![
            json!({ "at": 1, "state": "preparing", "v": 1 }),
            json!({ "at": 2, "state": "playing", "v": 1 }),
        ],
    ];
    let (s, log) = tv_server(answers).await;
    let answer = s
        .tool("den_play_on_tv", json!({ "type": "series", "id": 1399, "season": 1, "episode": 2 }))
        .await
        .unwrap();
    assert_eq!(
        (answer["state"].clone(), answer["confirmed"].clone(), answer["tv"].clone()),
        (json!("playing"), json!(true), json!("Living room"))
    );
    assert_eq!(answer["note"], "Playing on Living room.");
    // Read held at the request's own address, which only its id derives.
    let address = crate::results::address(answer["id"].as_str().unwrap()).unwrap();
    let reads: Vec<String> = log
        .lock()
        .unwrap()
        .iter()
        .filter(|c| c.1.starts_with("/play/result/"))
        .map(|c| c.1.clone())
        .collect();
    assert_eq!(reads[0], format!("/play/result/{address}?after=0&wait=2"));
    assert_eq!(reads[1], format!("/play/result/{address}?after=1&wait=2"));

    // Its asking again later: the same, without sending it twice.
    let status = s.tool("den_play_status", json!({ "id": answer["id"] })).await.unwrap();
    assert_eq!((status["state"].clone(), status["confirmed"].clone()), (json!("playing"), json!(true)));
    assert_eq!(append_bodies(&log).len(), 1, "a status sends nothing");
    assert!(s.tool("den_play_status", json!({ "id": "nope" })).await.unwrap_err().contains("id"));

    // No source: failed, with the reason and a way on; never confirmed.
    let mut answers = tv_answers();
    answers.tv = reporting_tv();
    answers.results = vec![vec![
        json!({ "at": 1, "state": "preparing", "v": 1 }),
        json!({ "at": 2, "reason": "no_source", "state": "failed", "v": 1 }),
    ]];
    let (s, _) = tv_server(answers).await;
    let answer = s.tool("den_play_on_tv", json!({ "type": "movie", "id": 550 })).await.unwrap();
    assert_eq!(
        (answer["state"].clone(), answer["reason"].clone(), answer["confirmed"].clone()),
        (json!("failed"), json!("no_source"), json!(false))
    );
    assert!(answer["note"].as_str().unwrap().contains("no playable source"), "{answer}");

    // Only preparing by the end of the wait: not confirmed, and how to check again.
    let mut answers = tv_answers();
    answers.tv = reporting_tv();
    answers.results = vec![vec![json!({ "at": 1, "state": "preparing", "v": 1 })]];
    let (s, _) = tv_server(answers).await;
    let answer = s.tool("den_play_on_tv", json!({ "type": "movie", "id": 550 })).await.unwrap();
    assert_eq!((answer["state"].clone(), answer["confirmed"].clone()), (json!("preparing"), json!(false)));
    assert!(answer["note"].as_str().unwrap().contains("den_play_status"));
}

#[tokio::test]
async fn a_reporting_tv_that_takes_a_play_and_says_nothing_refused_it() {
    // Taken from the queue, and no word: the TV refused it as it opened it (no play record, or too late).
    let mut answers = tv_answers();
    answers.tv = reporting_tv();
    answers.requests = vec![(200, json!({ "state": "taken" }))];
    let (s, _) = tv_server(answers).await;
    let started = std::time::Instant::now();
    let answer = s.tool("den_play_on_tv", json!({ "type": "movie", "id": 550 })).await.unwrap();
    assert_eq!((answer["state"].clone(), answer["confirmed"].clone()), (json!("taken"), json!(false)));
    assert!(answer["note"].as_str().unwrap().contains("took it but didn't start it"), "{answer}");
    assert!(started.elapsed() < std::time::Duration::from_secs(6), "it does not wait the whole while");
}

#[tokio::test]
async fn a_tv_from_before_lanes_still_plays_from_the_shared_queue() {
    // Awake, and on no lane: an old TV drains the shared TV queue, so the play goes there.
    let mut answers = tv_answers();
    answers.tv = (
        200,
        json!({ "online": true, "lastSeenAt": 1_790_000_000_000u64, "tvs": [
            { "tv": LIVING, "name": "Living room", "online": false, "lastSeenAt": 1_780_000_000_000u64 },
        ] }),
    );
    let (s, log) = tv_server(answers).await;
    let answer = s.tool("den_play_on_tv", json!({ "type": "movie", "id": 550 })).await.unwrap();
    assert!(answer.get("tv").is_none());
    assert!(append_bodies(&log)[0].get("tv").is_none());
}

#[tokio::test]
async fn play_arguments_are_checked_before_anything_is_asked() {
    let (s, log) = tv_server(tv_answers()).await;
    for (tool, arguments, said) in [
        ("den_play_on_tv", json!({ "type": "movie", "id": 550, "season": 1 }), "for series"),
        ("den_play_on_tv", json!({ "type": "series", "id": 1399, "episode": 2 }), "needs its season"),
        ("den_play_on_tv", json!({ "type": "show", "id": 1 }), "{type: movie|series, id}"),
        ("den_play_trailer", json!({ "type": "movie" }), "{type: movie|series, id}"),
    ] {
        let error = s.tool(tool, arguments).await.unwrap_err();
        assert!(error.contains(said), "{tool}: {error}");
    }
    assert!(log.lock().unwrap().is_empty());
}

#[test]
fn the_packed_rows_are_small() {
    // A watchlist of 5,000, Continue Watching of 500 and 50,000 plays take about a megabyte, not tens.
    let rows =
        |n: usize, per: &str| (0..n).map(|i| per.replace("{}", &i.to_string())).collect::<Vec<_>>().join(",");
    let compact = format!(
        r#"{{"at":1,"titles":[{}],"watchlist":[{}],"continue":[{}],"seen":[{}]}}"#,
        rows(12_000, r#"["movie",100{}]"#),
        rows(5_000, "[{},1]"),
        rows(500, r#"[{},"resume",null,null,0.5,1]"#),
        rows(50_000, "[1,null,null,{}]"),
    );
    let lists = crate::projection::Lists::parse(compact.as_bytes()).unwrap();
    assert!(lists.bytes() < 2 * 1024 * 1024, "{} bytes", lists.bytes());
}

#[test]
fn the_year_is_the_civil_year() {
    assert_eq!(crate::year_of(0), 1970);
    assert_eq!(crate::year_of(1_790_000_000), 2026);
    assert_eq!(crate::year_of(951_782_400), 2000, "29 February 2000");
}
