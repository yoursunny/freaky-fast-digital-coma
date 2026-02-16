use anyhow::Result;
use axum::{
    Router,
    response::IntoResponse,
    response::sse::{Event, Sse},
    routing::get,
};
use bpaf::Bpaf;
use std::{
    convert::Infallible,
    process::Stdio,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tokio::{
    io::{AsyncBufReadExt, BufReader},
    net::TcpListener,
};
use tokio_stream::{StreamExt, wrappers::LinesStream};

/// Deep Atlantic Storage app
#[derive(Debug, Clone, Bpaf)]
#[bpaf(options, fallback_to_usage)]
struct Args {
    /// Listen host:port
    #[bpaf(argument("HOSTPORT"), fallback(String::from("[::1]:3000")))]
    bind: String,
}

#[tokio::main]
async fn main() -> Result<()> {
    let args = args().run();
    serve(&args.bind).await?;
    Ok(())
}

async fn serve(bind: &str) -> Result<()> {
    let app = app();
    let listener = TcpListener::bind(bind).await?;
    axum::serve(listener, app).await?;
    Ok(())
}

fn app() -> Router {
    Router::new().route("/vmstat", get(vmstat_handler))
}

async fn vmstat_handler() -> impl IntoResponse {
    let mut child = tokio::process::Command::new("vmstat")
        .args(["-n", "1"])
        .stdout(Stdio::piped())
        .spawn()
        .expect("cannot start vmstat");

    let stdout = child.stdout.take().unwrap();
    let reader = BufReader::new(stdout);

    let stream = LinesStream::new(reader.lines()).map(|line| {
        let data = line.unwrap_or_else(|_| "Host I/O Hang...".to_string());
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("SystemTime before UNIX EPOCH!")
            .as_millis();
        Ok::<Event, Infallible>(Event::default().data(format!("{now} {data}")))
    });

    let hdr = [("Access-Control-Allow-Origin", "*")];
    let sse = Sse::new(stream).keep_alive(
        axum::response::sse::KeepAlive::new()
            .interval(Duration::from_secs(5))
            .text("keep-alive"),
    );
    (hdr, sse)
}
