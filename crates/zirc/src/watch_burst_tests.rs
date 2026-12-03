//! A slow hint recorder must not spend the one-shot watch's quiet interval.

use super::*;
use std::sync::Arc;
use tokio::io::BufReader;
use tokio::net::{UnixListener, UnixStream};
use tokio::sync::Notify;
use zirc_proto::Event;

fn news(event: Event) -> Response {
    let mut delivery = crate::lines::tests::delivery(event);
    delivery.why = Some(ipc::Why::Mention);
    Response::Delivery(delivery)
}

async fn answer(stream: UnixStream, recorded: Arc<Notify>) {
    let (read, mut write) = stream.into_split();
    let request = ipc::receive_request(&mut BufReader::new(read))
        .await
        .unwrap()
        .unwrap()
        .request;
    match request {
        Request::Watch { .. } => {
            let first = news(Event::Custom {
                kind: zirc_proto::ci::LANDING_KIND.into(),
                data: serde_json::json!({"state": "failed", "build": "7", "branch": "fix-login"}),
                text: "cc-1: build 7 of fix-login failed".into(),
            });
            ipc::send(&mut write, &first).await.unwrap();
            recorded.notified().await;
            // The next line arrives just after recording, within a fresh quiet interval.
            tokio::time::sleep(Duration::from_millis(20)).await;
            let last = news(Event::Text {
                body: "the rest of the wake".into(),
            });
            let _ = ipc::send(&mut write, &last).await;
            std::future::pending::<()>().await;
        }
        Request::Record { .. } => {
            tokio::time::sleep(ONCE_BURST + Duration::from_millis(100)).await;
            ipc::send(&mut write, &Response::Done).await.unwrap();
            recorded.notify_one();
        }
        _ => {
            ipc::send(
                &mut write,
                &Response::Error {
                    message: "not needed in this test".into(),
                },
            )
            .await
            .unwrap();
        }
    }
}

#[tokio::test]
async fn a_slow_hint_record_does_not_end_the_burst_before_its_next_line() {
    let home = tempfile::tempdir_in("/tmp").unwrap();
    let socket = home.path().join("zircd.sock");
    let listener = UnixListener::bind(&socket).unwrap();
    let server = tokio::spawn(async move {
        let recorded = Arc::new(Notify::new());
        let mut connections = tokio::task::JoinSet::new();
        loop {
            let (stream, _) = listener.accept().await.unwrap();
            connections.spawn(answer(stream, recorded.clone()));
        }
    });
    let hints = std::sync::Mutex::new(watch_hints(home.path(), Some("cc-1"), &[]));
    let how = How {
        all: false,
        json: false,
        filter: None,
        stop_at: None,
        follow: &[],
        channels: &[],
        level: None,
        once: true,
        hints: &hints,
    };
    let mut out = Vec::new();
    let watched = tokio::time::timeout(
        Duration::from_secs(3),
        watch_as(&socket, &how, Some("cc-1"), None, &mut out),
    )
    .await;
    server.abort();
    watched.unwrap().unwrap();
    let text = String::from_utf8(out).unwrap();
    assert!(text.contains("hint (default)"), "{text}");
    assert!(text.contains("the rest of the wake"), "{text}");
}
