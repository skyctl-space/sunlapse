//! The review in a browser, for working on the interface: `cargo run --release -p sunlapse-review --example serve`, then http://127.0.0.1:4174
//! (another port with the variable PORT).
//! Only this computer can reach it, and only pages it serves itself: a call from another site is refused.

use std::path::Path;
use std::sync::Arc;
use sunlapse_review::Review;
use sunlapse_tools::Config;
use tiny_http::{Header, Response, Server};

fn main() {
    let review = Arc::new(Review::new(Config::load().expect("the settings")));
    let host = format!("127.0.0.1:{}", std::env::var("PORT").unwrap_or("4174".into()));
    let server = Arc::new(Server::http(&host).expect("a free port"));
    println!("http://{host}");
    let threads: Vec<_> = (0..8)
        .map(|_| {
            let (server, review, me) = (server.clone(), review.clone(), host.clone());
            std::thread::spawn(move || {
                while let Ok(mut q) = server.recv() {
                    let own = q.headers().iter().all(|h| !h.field.equiv("Origin") || h.value.as_str() == format!("http://{me}"));
                    let host = q.headers().iter().any(|h| h.field.equiv("Host") && h.value.as_str() == me);
                    let url = q.url().to_string();
                    let mut body = String::new();
                    let _ = q.as_reader().read_to_string(&mut body);
                    let (code, kind, data) = if own && host { answer(&review, &url, &body) } else { (403, "text/plain", b"refused".to_vec()) };
                    let kind = Header::from_bytes("Content-Type", kind).unwrap();
                    let _ = q.respond(Response::from_data(data).with_status_code(code).with_header(kind));
                }
            })
        })
        .collect();
    threads.into_iter().for_each(|t| t.join().unwrap());
}

fn answer(r: &Review, url: &str, body: &str) -> (u16, &'static str, Vec<u8>) {
    let parts: Vec<&str> = url.split('?').next().unwrap_or("").trim_matches('/').split('/').collect();
    match &parts[..] {
        ["call", name] => match r.call(name, &serde_json::from_str(body).unwrap_or_default()) {
            Ok(v) => (200, "application/json", v.to_string().into_bytes()),
            Err(e) => (400, "text/plain; charset=utf-8", format!("{e:#}").into_bytes()),
        },
        ["frame", rest @ ..] => match r.at(&rest.join("/"), url.split_once('?').map_or("", |u| u.1)) {
            Ok((kind, b)) => (200, kind, b),
            Err(e) => (404, "text/plain; charset=utf-8", format!("{e:#}").into_bytes()),
        },
        [file] => {
            let name = if file.is_empty() { "index.html" } else { file };
            let kind = match name.rsplit('.').next() {
                Some("js") => "text/javascript",
                Some("css") => "text/css",
                Some("png") => "image/png",
                _ => "text/html; charset=utf-8",
            };
            let ui = Path::new(env!("CARGO_MANIFEST_DIR")).join("ui");
            std::fs::read(ui.join(name)).map_or((404, "text/plain", vec![]), |b| (200, kind, b))
        }
        _ => (404, "text/plain", vec![]),
    }
}
