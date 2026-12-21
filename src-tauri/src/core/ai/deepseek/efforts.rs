//! Same ordered model rules as the composer. Clamp again for stored settings
//! and requests made outside the composer.
use crate::models::settings::ReasoningEffort as Effort;
use regex::Regex;
use std::sync::LazyLock;

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct Rule {
    pattern: String,
    levels: Vec<Effort>,
    default_level: Effort,
    wire: Wire,
    #[serde(default)]
    responses_max: bool,
}

#[derive(Clone, Copy, serde::Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub(super) enum Wire {
    Effort,
    Adaptive,
    Toggle,
    DeepSeek,
    Qwen,
}

static RULES: LazyLock<Vec<(Regex, Rule)>> = LazyLock::new(|| {
    let rules: Vec<Rule> = serde_json::from_str(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../src/lib/modelEfforts.json"
    )))
    .expect("invalid model effort rules");
    rules
        .into_iter()
        .map(|rule| {
            assert!(rule.levels.contains(&rule.default_level));
            (Regex::new(&rule.pattern).expect("model pattern"), rule)
        })
        .collect()
});

pub(super) fn resolve(model: &str, effort: Effort, responses: bool) -> Option<(Wire, Effort)> {
    let id = model.trim().to_ascii_lowercase();
    let (_, rule) = RULES.iter().find(|(pattern, _)| pattern.is_match(&id))?;
    let selected = if responses && rule.responses_max && effort == Effort::Max {
        effort
    } else {
        clamp(&rule.levels, effort, rule.default_level)
    };
    Some((rule.wire, selected))
}

fn clamp(levels: &[Effort], effort: Effort, default: Effort) -> Effort {
    if levels.contains(&effort) {
        effort
    } else if matches!(effort, Effort::Disabled | Effort::None) {
        levels
            .iter()
            .copied()
            .find(|v| matches!(v, Effort::Disabled | Effort::None))
            .unwrap_or(default)
    } else {
        levels
            .iter()
            .copied()
            .filter(|v| !matches!(v, Effort::Disabled | Effort::None))
            .min_by_key(|v| {
                (
                    (*v as u8).abs_diff(effort as u8),
                    std::cmp::Reverse(*v as u8),
                )
            })
            .unwrap_or(default)
    }
}

use super::anthropic::WireProtocol;
use serde_json::{json, Value};

/// Explicit configuration replaces inferred parameters, including for unknown IDs.
pub(super) fn apply_custom(
    body: &mut Value,
    model: &str,
    protocol: WireProtocol,
    levels: &[Effort],
    requested: Effort,
) {
    let Some(map) = body.as_object_mut() else {
        return;
    };
    for key in [
        "thinking",
        "enable_thinking",
        "reasoning",
        "reasoning_effort",
        "output_config",
    ] {
        map.remove(key);
    }
    let Some(&default) = levels.first() else {
        return;
    };
    let level = clamp(levels, requested, default);
    let toggle = levels.contains(&Effort::Disabled);
    let enabled = level != Effort::Disabled;
    let id = model.to_ascii_lowercase();
    let switch_only = toggle && levels.len() == 2 && levels.contains(&Effort::High);
    if toggle && level != Effort::None {
        if protocol == WireProtocol::ChatCompletions && id.contains("qwen") {
            body["enable_thinking"] = json!(enabled);
        } else {
            let mode = if !enabled {
                "disabled"
            } else if protocol == WireProtocol::AnthropicMessages
                && (id.contains("claude") || id.contains("minimax"))
            {
                "adaptive"
            } else {
                "enabled"
            };
            body["thinking"] = json!({"type":mode});
        }
        if !enabled
            || (switch_only
                && (id.contains("mimo")
                    || id.contains("minimax-m3")
                    || id.contains("kimi-k2")
                    || id.contains("qwen")))
        {
            return;
        }
    }
    match protocol {
        WireProtocol::ChatCompletions => body["reasoning_effort"] = json!(level),
        WireProtocol::Responses => body["reasoning"] = json!({"effort":level}),
        WireProtocol::AnthropicMessages => {
            if level == Effort::None {
                body["thinking"] = json!({"type":"disabled"});
            } else {
                if !toggle && id.contains("claude") {
                    body["thinking"] = json!({"type":"adaptive"});
                }
                body["output_config"] = json!({"effort":level});
            }
        }
    }
}

#[test]
fn custom_effort_overrides_protocol_defaults() {
    let levels = [Effort::Low, Effort::Max];
    let mut body = json!({"model":"alias","reasoning":{"effort":"high"}});
    for (protocol, path) in [
        (WireProtocol::Responses, "/reasoning/effort"),
        (WireProtocol::ChatCompletions, "/reasoning_effort"),
        (WireProtocol::AnthropicMessages, "/output_config/effort"),
    ] {
        apply_custom(&mut body, "alias", protocol, &levels, Effort::Max);
        assert_eq!(body.pointer(path), Some(&json!("max")));
        apply_custom(&mut body, "alias", protocol, &[], Effort::Max);
        assert_eq!(body, json!({"model":"alias"}));
    }
    apply_custom(
        &mut body,
        "alias",
        WireProtocol::ChatCompletions,
        &levels,
        Effort::Disabled,
    );
    assert_eq!(body["reasoning_effort"], "low");
}
