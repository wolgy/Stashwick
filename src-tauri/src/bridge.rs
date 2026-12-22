//! The app's commands over HTTP on localhost, for the scripts that render the real UI in a browser
//! (scripts/media): the page's `invoke` posts `{cmd, args}` here, and the answer is what the app's
//! handler returns, from a real repository. Built only with the `screenshots` feature.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::Arc;

use tauri::ipc::{CallbackFn, InvokeBody, InvokeResponseBody};
use tauri::test::{INVOKE_KEY, get_ipc_response, mock_builder, mock_context, noop_assets};
use tauri::webview::InvokeRequest;

/// Runs the commands in `handler` for every request to `addr` (e.g. 127.0.0.1:7091), until killed.
pub fn serve(addr: &str, handler: impl Fn(tauri::ipc::Invoke<tauri::test::MockRuntime>) -> bool + Send + Sync + 'static) {
    let app = mock_builder().invoke_handler(handler).build(mock_context(noop_assets())).expect("mock app");
    let webview = tauri::WebviewWindowBuilder::new(&app, "main", Default::default()).build().expect("mock webview");
    let webview = Arc::new(webview);
    let listener = TcpListener::bind(addr).unwrap_or_else(|e| panic!("listen on {addr}: {e}"));
    eprintln!("ipc bridge on http://{addr}");
    for stream in listener.incoming().flatten() {
        let webview = webview.clone();
        // one thread per request: the page sends several at once, and some take a while
        std::thread::spawn(move || {
            let _ = answer(stream, |cmd, args| run(&webview, cmd, args));
        });
    }
}

/// One command, as the app would run it: Ok with its JSON result, Err with its JSON error.
fn run(webview: &tauri::WebviewWindow<tauri::test::MockRuntime>, cmd: String, args: serde_json::Value) -> Result<String, String> {
    let request = InvokeRequest {
        cmd,
        callback: CallbackFn(0),
        error: CallbackFn(1),
        url: if cfg!(windows) { "http://tauri.localhost" } else { "tauri://localhost" }.parse().unwrap(),
        body: InvokeBody::Json(args),
        headers: Default::default(),
        invoke_key: INVOKE_KEY.to_string(),
    };
    match get_ipc_response(webview, request) {
        Ok(InvokeResponseBody::Json(json)) => Ok(json),
        Ok(InvokeResponseBody::Raw(bytes)) => Ok(serde_json::to_string(&bytes).unwrap()),
        Err(e) => Err(e.to_string()),
    }
}

/// Reads one HTTP request (POST, a JSON body `{cmd, args}`) and writes the answer: 200 with the
/// result, or 500 with the command's error. CORS is open: the page comes from the dev server's port.
fn answer(stream: TcpStream, run: impl Fn(String, serde_json::Value) -> Result<String, String>) -> std::io::Result<()> {
    let mut reader = BufReader::new(stream.try_clone()?);
    let mut line = String::new();
    reader.read_line(&mut line)?;
    let preflight = line.starts_with("OPTIONS");
    let mut length = 0;
    loop {
        let mut header = String::new();
        reader.read_line(&mut header)?;
        if header.trim().is_empty() {
            break;
        }
        if let Some((name, value)) = header.split_once(':')
            && name.eq_ignore_ascii_case("content-length")
        {
            length = value.trim().parse().unwrap_or(0);
        }
    }
    let (status, body) = if preflight {
        ("204 No Content", String::new())
    } else {
        let mut body = vec![0; length];
        reader.read_exact(&mut body)?;
        let request: serde_json::Value = serde_json::from_slice(&body).unwrap_or_default();
        let cmd = request["cmd"].as_str().unwrap_or_default().to_string();
        let args = request.get("args").cloned().unwrap_or_else(|| serde_json::json!({}));
        match run(cmd, args) {
            Ok(json) => ("200 OK", json),
            Err(json) => ("500 Internal Server Error", json),
        }
    };
    let mut out = stream;
    write!(
        out,
        "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nAccess-Control-Allow-Origin: *\r\n\
         Access-Control-Allow-Headers: content-type\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
}
