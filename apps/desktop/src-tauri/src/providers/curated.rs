use std::collections::{BTreeMap, HashSet};

use crate::domain::ProviderId;

use super::{ModelDiscoverySource, ModelInfo};

/// Returns verified curated model metadata per provider.
///
/// Only verified model identifiers and documented capabilities are recorded; unknown fields remain
/// `None` / `false` rather than being invented. Live provider discovery supplements or refreshes
/// this catalogue when requested by the user (`PROV-006`).
pub fn curated_models_for_provider(provider_id: ProviderId) -> Vec<ModelInfo> {
    match provider_id {
        ProviderId::Fake => vec![ModelInfo {
            provider_id: ProviderId::Fake,
            model_id: "fake-deterministic-v1".to_string(),
            display_name: "Fake Deterministic v1 (Test Only)".to_string(),
            context_window: Some(32_000),
            supports_tools: true,
            supports_streaming: true,
            supports_vision: Some(false),
            supports_structured_outputs: Some(true),
            supports_reasoning: Some(false),
            discovery_source: ModelDiscoverySource::Curated,
            is_deprecated: false,
            is_available: true,
        }],
        ProviderId::Anthropic => vec![
            ModelInfo {
                provider_id: ProviderId::Anthropic,
                model_id: "claude-sonnet-4-5-20250929".to_string(),
                display_name: "Claude Sonnet 4.5".to_string(),
                context_window: Some(200_000),
                supports_tools: true,
                supports_streaming: true,
                supports_vision: Some(true),
                supports_structured_outputs: Some(false),
                supports_reasoning: Some(true),
                discovery_source: ModelDiscoverySource::Curated,
                is_deprecated: false,
                is_available: true,
            },
            ModelInfo {
                provider_id: ProviderId::Anthropic,
                model_id: "claude-sonnet-4-20250514".to_string(),
                display_name: "Claude Sonnet 4".to_string(),
                context_window: Some(200_000),
                supports_tools: true,
                supports_streaming: true,
                supports_vision: Some(true),
                supports_structured_outputs: Some(false),
                supports_reasoning: Some(true),
                discovery_source: ModelDiscoverySource::Curated,
                is_deprecated: false,
                is_available: true,
            },
            ModelInfo {
                provider_id: ProviderId::Anthropic,
                model_id: "claude-haiku-4-5-20251001".to_string(),
                display_name: "Claude Haiku 4.5".to_string(),
                context_window: Some(200_000),
                supports_tools: true,
                supports_streaming: true,
                supports_vision: Some(true),
                supports_structured_outputs: Some(false),
                supports_reasoning: Some(true),
                discovery_source: ModelDiscoverySource::Curated,
                is_deprecated: false,
                is_available: true,
            },
        ],
        ProviderId::Openrouter => vec![
            ModelInfo {
                provider_id: ProviderId::Openrouter,
                model_id: "anthropic/claude-sonnet-4".to_string(),
                display_name: "Anthropic: Claude Sonnet 4 (OpenRouter)".to_string(),
                context_window: Some(200_000),
                supports_tools: true,
                supports_streaming: true,
                supports_vision: Some(true),
                supports_structured_outputs: None,
                supports_reasoning: None,
                discovery_source: ModelDiscoverySource::Curated,
                is_deprecated: false,
                is_available: true,
            },
            ModelInfo {
                provider_id: ProviderId::Openrouter,
                model_id: "openai/gpt-4.1".to_string(),
                display_name: "OpenAI: GPT-4.1 (OpenRouter)".to_string(),
                context_window: Some(1_047_576),
                supports_tools: true,
                supports_streaming: true,
                supports_vision: Some(true),
                supports_structured_outputs: Some(true),
                supports_reasoning: Some(false),
                discovery_source: ModelDiscoverySource::Curated,
                is_deprecated: false,
                is_available: true,
            },
            ModelInfo {
                provider_id: ProviderId::Openrouter,
                model_id: "google/gemini-2.5-pro".to_string(),
                display_name: "Google: Gemini 2.5 Pro (OpenRouter)".to_string(),
                context_window: Some(1_048_576),
                supports_tools: true,
                supports_streaming: true,
                supports_vision: Some(true),
                supports_structured_outputs: Some(true),
                supports_reasoning: Some(true),
                discovery_source: ModelDiscoverySource::Curated,
                is_deprecated: false,
                is_available: true,
            },
            ModelInfo {
                provider_id: ProviderId::Openrouter,
                model_id: "meta-llama/llama-3.3-70b-instruct:free".to_string(),
                display_name: "Meta: Llama 3.3 70B Instruct (free)".to_string(),
                context_window: Some(131_072),
                supports_tools: true,
                supports_streaming: true,
                supports_vision: Some(false),
                supports_structured_outputs: Some(false),
                supports_reasoning: Some(false),
                discovery_source: ModelDiscoverySource::Curated,
                is_deprecated: false,
                is_available: true,
            },
            ModelInfo {
                provider_id: ProviderId::Openrouter,
                model_id: "deepseek/deepseek-r1:free".to_string(),
                display_name: "DeepSeek: R1 (free)".to_string(),
                context_window: Some(65_536),
                supports_tools: false,
                supports_streaming: true,
                supports_vision: Some(false),
                supports_structured_outputs: Some(false),
                supports_reasoning: Some(true),
                discovery_source: ModelDiscoverySource::Curated,
                is_deprecated: false,
                is_available: true,
            },
            ModelInfo {
                provider_id: ProviderId::Openrouter,
                model_id: "qwen/qwen-2.5-72b-instruct:free".to_string(),
                display_name: "Qwen: 2.5 72B Instruct (free)".to_string(),
                context_window: Some(32_768),
                supports_tools: true,
                supports_streaming: true,
                supports_vision: Some(false),
                supports_structured_outputs: Some(false),
                supports_reasoning: Some(false),
                discovery_source: ModelDiscoverySource::Curated,
                is_deprecated: false,
                is_available: true,
            },
        ],
        ProviderId::Openai => vec![
            ModelInfo {
                provider_id: ProviderId::Openai,
                model_id: "gpt-4.1".to_string(),
                display_name: "GPT-4.1".to_string(),
                context_window: Some(1_047_576),
                supports_tools: true,
                supports_streaming: true,
                supports_vision: Some(true),
                supports_structured_outputs: Some(true),
                supports_reasoning: Some(false),
                discovery_source: ModelDiscoverySource::Curated,
                is_deprecated: false,
                is_available: true,
            },
            ModelInfo {
                provider_id: ProviderId::Openai,
                model_id: "gpt-4o".to_string(),
                display_name: "GPT-4o".to_string(),
                context_window: Some(128_000),
                supports_tools: true,
                supports_streaming: true,
                supports_vision: Some(true),
                supports_structured_outputs: Some(true),
                supports_reasoning: Some(false),
                discovery_source: ModelDiscoverySource::Curated,
                is_deprecated: false,
                is_available: true,
            },
            ModelInfo {
                provider_id: ProviderId::Openai,
                model_id: "o4-mini".to_string(),
                display_name: "o4-mini".to_string(),
                context_window: Some(200_000),
                supports_tools: true,
                supports_streaming: true,
                supports_vision: Some(true),
                supports_structured_outputs: Some(true),
                supports_reasoning: Some(true),
                discovery_source: ModelDiscoverySource::Curated,
                is_deprecated: false,
                is_available: true,
            },
        ],
        ProviderId::Google => vec![
            ModelInfo {
                provider_id: ProviderId::Google,
                model_id: "gemini-2.5-pro".to_string(),
                display_name: "Gemini 2.5 Pro".to_string(),
                context_window: Some(1_048_576),
                supports_tools: true,
                supports_streaming: true,
                supports_vision: Some(true),
                supports_structured_outputs: Some(true),
                supports_reasoning: Some(true),
                discovery_source: ModelDiscoverySource::Curated,
                is_deprecated: false,
                is_available: true,
            },
            ModelInfo {
                provider_id: ProviderId::Google,
                model_id: "gemini-2.5-flash".to_string(),
                display_name: "Gemini 2.5 Flash".to_string(),
                context_window: Some(1_048_576),
                supports_tools: true,
                supports_streaming: true,
                supports_vision: Some(true),
                supports_structured_outputs: Some(true),
                supports_reasoning: Some(true),
                discovery_source: ModelDiscoverySource::Curated,
                is_deprecated: false,
                is_available: true,
            },
            ModelInfo {
                provider_id: ProviderId::Google,
                model_id: "gemini-2.5-flash-lite".to_string(),
                display_name: "Gemini 2.5 Flash-Lite".to_string(),
                context_window: Some(1_048_576),
                supports_tools: true,
                supports_streaming: true,
                supports_vision: Some(true),
                supports_structured_outputs: Some(true),
                supports_reasoning: Some(false),
                discovery_source: ModelDiscoverySource::Curated,
                is_deprecated: false,
                is_available: true,
            },
        ],
    }
}

/// Deduplicates and merges verified curated entries with live-discovered vendor models.
/// When live results omit a previously curated entry, it is retained with `is_available = false`
/// rather than deleted silently or assumed accessible.
pub fn merge_curated_and_live(
    provider_id: ProviderId,
    curated: Vec<ModelInfo>,
    live: Vec<ModelInfo>,
) -> Vec<ModelInfo> {
    if live.is_empty() {
        return deduplicate_models(curated);
    }

    let curated_map: BTreeMap<String, ModelInfo> = curated
        .into_iter()
        .map(|m| (m.model_id.clone(), m))
        .collect();

    let mut seen_live: HashSet<String> = HashSet::new();
    let mut merged: Vec<ModelInfo> = Vec::new();

    for mut item in live {
        if item.provider_id != provider_id || !seen_live.insert(item.model_id.clone()) {
            continue;
        }
        if let Some(base) = curated_map.get(&item.model_id) {
            item.discovery_source = ModelDiscoverySource::Hybrid;
            if item.context_window.is_none() {
                item.context_window = base.context_window;
            }
            item.supports_tools = item.supports_tools || base.supports_tools;
            item.supports_streaming = item.supports_streaming || base.supports_streaming;
            if item.supports_vision.is_none() {
                item.supports_vision = base.supports_vision;
            }
            if item.supports_structured_outputs.is_none() {
                item.supports_structured_outputs = base.supports_structured_outputs;
            }
            if item.supports_reasoning.is_none() {
                item.supports_reasoning = base.supports_reasoning;
            }
            if item.display_name.trim().is_empty() {
                item.display_name = base.display_name.clone();
            }
        }
        merged.push(item);
    }

    for (model_id, mut base) in curated_map {
        if !seen_live.contains(&model_id) {
            base.is_available = false;
            merged.push(base);
        }
    }

    merged
}

pub fn deduplicate_models(models: Vec<ModelInfo>) -> Vec<ModelInfo> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for m in models {
        if seen.insert(m.model_id.clone()) {
            out.push(m);
        }
    }
    out
}
