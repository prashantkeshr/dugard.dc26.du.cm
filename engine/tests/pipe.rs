use guard_engine::api::Engine;
use guard_engine::pipe;
use guard_engine::store::Store;
use std::sync::Arc;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::windows::named_pipe::ClientOptions;

#[tokio::test]
async fn one_request_per_line() {
    let engine = Arc::new(Engine::new(Store::memory().unwrap(), Box::new(|_| Default::default()), vec![]));
    let name = format!(r"\\.\pipe\dhurta-guard-test-{}", std::process::id());
    let server = pipe::bind(&name).unwrap();
    tokio::spawn(pipe::serve(engine, name.clone(), server));
    for _ in 0..2 {
        let mut client = BufReader::new(ClientOptions::new().open(&name).unwrap());
        client.write_all(b"{\"method\":\"status\",\"params\":{}}\n{\"method\":\"setProtection\"}\nnot json\n").await.unwrap();
        let mut answers = Vec::new();
        for _ in 0..3 {
            let mut line = String::new();
            client.read_line(&mut line).await.unwrap();
            answers.push(serde_json::from_str::<serde_json::Value>(&line).unwrap());
        }
        assert_eq!(answers[0]["ok"]["source"], "engine");
        assert!(answers[1]["error"].as_str().unwrap().contains("as administrator to block"));
        assert!(answers[2]["error"].is_string());
    }
}

#[test]
fn a_second_engine_cannot_take_the_same_pipe() {
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let _inside = runtime.enter();
    let name = format!(r"\\.\pipe\dhurta-guard-twice-{}", std::process::id());
    let _first = pipe::bind(&name).unwrap();
    assert!(pipe::bind(&name).is_err());
}
