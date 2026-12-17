//! Live checks against the real Anthropic Messages API.
//!
//! They spend a few cents, so they are `#[ignore]`d and need both
//! `OPENTYPELESS_LIVE_ANTHROPIC=1` and `ANTHROPIC_API_KEY`. The key is never printed.
//!
//! Run: `OPENTYPELESS_LIVE_ANTHROPIC=1 cargo test --lib live_anthropic -- --ignored --nocapture`
//! Limit models with `OPENTYPELESS_LIVE_MODELS=claude-opus-5-5,claude-sonnet-4-6`.

use crate::llm::protocol;
use serde_json::json;

const BASE_URL: &str = "https://api.anthropic.com/v1";

fn live_key() -> Option<String> {
    if std::env::var("OPENTYPELESS_LIVE_ANTHROPIC").as_deref() != Ok("1") {
        return None;
    }
    std::env::var("ANTHROPIC_API_KEY")
        .ok()
        .filter(|key| !key.trim().is_empty())
}

fn models() -> Vec<String> {
    std::env::var("OPENTYPELESS_LIVE_MODELS")
        .ok()
        .map(|list| list.split(',').map(|m| m.trim().to_string()).collect())
        .unwrap_or_else(|| {
            [
                // Every model GET /v1/models listed on 2026-12-18.
                "claude-fable-5-2",
                "claude-fable-5-1",
                "claude-fable-5",
                "claude-opus-5-5",
                "claude-sonnet-5-5",
                "claude-haiku-5-5",
                "claude-opus-5",
                "claude-sonnet-5",
                "claude-opus-4-8",
                "claude-opus-4-7",
                "claude-opus-4-6",
                "claude-sonnet-4-6",
                "claude-opus-4-5-20251101",
                "claude-haiku-4-5-20251001",
                // The retired former preset, still saved in older configs.
                "claude-sonnet-4-0",
            ]
            .map(str::to_string)
            .to_vec()
        })
}

async fn send(
    client: &reqwest::Client,
    key: &str,
    body: &serde_json::Value,
) -> (u16, serde_json::Value) {
    let url = protocol::chat_endpoint("claude", BASE_URL).unwrap();
    let request = client.post(url).header("Content-Type", "application/json");
    let response = protocol::apply_auth_headers(request, "claude", BASE_URL, key)
        .json(body)
        .timeout(std::time::Duration::from_secs(120))
        .send()
        .await
        .expect("request failed");
    let status = response.status().as_u16();
    let text = response.text().await.unwrap_or_default();
    (
        status,
        serde_json::from_str(&text).unwrap_or(json!({ "raw": text })),
    )
}

fn summary(status: u16, body: &serde_json::Value) -> String {
    if status != 200 {
        return format!("HTTP {status}: {}", body["error"]["message"]);
    }
    let blocks: Vec<String> = body["content"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|b| match b["type"].as_str() {
            Some("text") => format!(
                "text({:?})",
                b["text"]
                    .as_str()
                    .unwrap_or("")
                    .chars()
                    .take(40)
                    .collect::<String>()
            ),
            Some(other) => other.to_string(),
            None => "?".into(),
        })
        .collect();
    format!(
        "stop={} out_tokens={} blocks=[{}]",
        body["stop_reason"],
        body["usage"]["output_tokens"],
        blocks.join(", ")
    )
}

/// Prints what each model returns for the request shapes the app sends.
#[tokio::test]
#[ignore]
async fn live_anthropic_explore_request_shapes() {
    let Some(key) = live_key() else {
        eprintln!("skipped: set OPENTYPELESS_LIVE_ANTHROPIC=1 and ANTHROPIC_API_KEY");
        return;
    };
    let client = reqwest::Client::new();
    for model in models() {
        let probe = protocol::build_chat_body(
            "claude",
            BASE_URL,
            &model,
            vec![json!({"role": "user", "content": "hi"})],
            1,
            0.3,
            false,
        );
        let app_config = crate::storage::AppConfig {
            llm_provider: "claude".into(),
            llm_base_url: BASE_URL.into(),
            llm_model: model.clone(),
            ..Default::default()
        };
        let ask = crate::commands::ask::build_byok_ask_body_for_config(
            &app_config,
            "Explain briefly why the sky is blue and why sunsets look red.",
            None,
        )
        .unwrap();
        let (s1, b1) = send(&client, &key, &probe).await;
        let (s2, b2) = send(&client, &key, &ask).await;
        let text = protocol::response_text(protocol::LlmApiKind::AnthropicMessages, &b2);
        eprintln!(
            "{model}\n  probe: {}\n  ask:   {}\n  ask body keys: {:?} text_chars={}",
            summary(s1, &b1),
            summary(s2, &b2),
            ask.as_object().unwrap().keys().collect::<Vec<_>>(),
            text.chars().count()
        );
    }
}

fn polish_request(raw_text: &str) -> crate::llm::PolishRequest {
    crate::llm::PolishRequest {
        preferred_language: "ko".into(),
        language_variants: Default::default(),
        raw_text: raw_text.into(),
        context: crate::app_detector::types::ContextProfile::general_native().summary(),
        dictionary: vec![],
        correction_rules: vec![],
        polish_style: "clean".into(),
        personal_style_prompt: String::new(),
        mapped_scene_prompt: String::new(),
        active_scene_prompt: String::new(),
        polish_custom_prompt: String::new(),
        translate_enabled: false,
        target_lang: String::new(),
        selected_text: None,
        operation_id: None,
        voice_intent: crate::voice_intent::VoiceIntent::from_parts(
            crate::voice_intent::VoiceIntentKind::DictateInsert,
            crate::voice_intent::VoiceOutputPlacement::InsertAtCursor,
            1.0,
            None,
            None,
            None,
            None,
        )
        .unwrap(),
    }
}

/// Runs every Anthropic code path the app uses, through the app's own functions,
/// against each model, and fails if any of them errors.
#[tokio::test]
#[ignore]
async fn live_anthropic_full_app_flows() {
    use crate::llm::LlmProvider;
    let Some(key) = live_key() else {
        eprintln!("skipped: set OPENTYPELESS_LIVE_ANTHROPIC=1 and ANTHROPIC_API_KEY");
        return;
    };
    let client = reqwest::Client::new();
    let provider = crate::llm::openai::OpenAiProvider::with_client(client.clone());
    let raw = "음 그러니까 내일 오전 열 시에 회의가 있는데 어 자료를 미리 공유해 주시면 좋겠어요";
    let questions: [(&str, Option<&str>); 4] = [
        ("What is the capital of France?", None),
        (
            "Explain briefly why the sky is blue and why sunsets look red.",
            None,
        ),
        ("하늘이 왜 파란지, 노을은 왜 붉은지 간단히 설명해 줘.", None),
        (
            "Translate this into English.",
            Some("내일 회의 자료를 미리 공유해 주세요."),
        ),
    ];
    let mut failures = Vec::new();

    // Model list: one call, independent of the model.
    let url = protocol::models_endpoint("claude", BASE_URL).unwrap();
    let response = protocol::apply_auth_headers(client.get(url), "claude", BASE_URL, &key)
        .send()
        .await
        .unwrap();
    match crate::commands::llm::models_from_response(response).await {
        Ok(models) => eprintln!("models: {} listed", models.len()),
        Err(error) => failures.push(format!("models list: {error}")),
    }

    for model in models() {
        let mut report = vec![format!("{model}")];
        let mut fail = |what: &str, error: String, report: &mut Vec<String>| {
            report.push(format!("  FAIL {what}: {error}"));
            failures.push(format!("{model} {what}: {error}"));
        };

        // Connection test and benchmark probe.
        let probe = protocol::build_chat_body(
            "claude",
            BASE_URL,
            &model,
            vec![json!({"role": "user", "content": "hi"})],
            1,
            0.3,
            false,
        );
        let request = client
            .post(protocol::chat_endpoint("claude", BASE_URL).unwrap())
            .header("Content-Type", "application/json");
        let response = protocol::apply_auth_headers(request, "claude", BASE_URL, &key)
            .json(&probe)
            .send()
            .await
            .unwrap();
        let status = response.status();
        if !status.is_success() {
            let text = response.text().await.unwrap_or_default();
            fail("probe", format!("HTTP {status}: {text}"), &mut report);
        } else {
            match crate::commands::llm::validate_model_probe_response(response).await {
                Ok(()) => report.push("  ok probe".into()),
                Err(error) => fail("probe", error, &mut report),
            }
        }

        // Dictation polish, non-streaming and streaming.
        let config = crate::llm::LlmConfig {
            provider: "claude".into(),
            api_key: key.clone(),
            model: model.clone(),
            base_url: BASE_URL.into(),
            max_tokens: 4096,
            temperature: 0.3,
        };
        let request = polish_request(raw);
        for streaming in [false, true] {
            let chunks = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
            let counter = chunks.clone();
            let callback: crate::llm::ChunkCallback = Box::new(move |_| {
                counter.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            });
            let started = std::time::Instant::now();
            let result = provider
                .polish(&config, &request, streaming.then_some(&callback))
                .await;
            let label = if streaming {
                "polish(stream)"
            } else {
                "polish"
            };
            match result {
                Ok(response) if !response.polished_text.trim().is_empty() => report.push(format!(
                    "  ok {label} {}ms chunks={} -> {:?}",
                    started.elapsed().as_millis(),
                    chunks.load(std::sync::atomic::Ordering::SeqCst),
                    response.polished_text
                )),
                Ok(_) => fail(label, "empty polished text".into(), &mut report),
                Err(error) => fail(label, error.to_string(), &mut report),
            }
        }

        // Ask (voice question), short answers and a transformation.
        let app_config = crate::storage::AppConfig {
            llm_provider: "claude".into(),
            llm_base_url: BASE_URL.into(),
            llm_model: model.clone(),
            selected_text_enabled: true,
            ..Default::default()
        };
        for (question, selected) in questions {
            let started = std::time::Instant::now();
            match crate::commands::ask::ask_via_byok(&client, &app_config, &key, question, selected)
                .await
            {
                Ok(answer) => report.push(format!(
                    "  ok ask {}ms -> {:?}",
                    started.elapsed().as_millis(),
                    answer.chars().take(70).collect::<String>()
                )),
                Err(error) => fail(&format!("ask {question:?}"), error, &mut report),
            }
        }
        eprintln!("{}", report.join("\n"));
    }

    assert!(
        failures.is_empty(),
        "live failures:\n{}",
        failures.join("\n")
    );
}
