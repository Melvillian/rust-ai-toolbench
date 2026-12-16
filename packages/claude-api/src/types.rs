use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Model used when [`CallClaudeOptions::model`] is `None`.
pub const DEFAULT_MODEL: &str = "claude-opus-5";
/// `max_tokens` used when [`CallClaudeOptions::max_tokens`] is `None`.
pub const DEFAULT_MAX_TOKENS: u32 = 16_000;
/// Value of the `anthropic-version` header.
pub const ANTHROPIC_VERSION: &str = "2023-06-01";
/// Base URL used unless overridden (`ANTHROPIC_BASE_URL` or
/// [`crate::ClaudeClient::with_base_url`]).
pub const DEFAULT_BASE_URL: &str = "https://api.anthropic.com";

/// Beta header that enables server-side fallbacks.
pub(crate) const FALLBACKS_BETA_HEADER: &str = "server-side-fallback-2026-07-01";

/// Who authored a message.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    /// The caller.
    User,
    /// The model.
    Assistant,
}

/// A single conversation turn sent to the API.
///
/// `content` is kept as raw JSON so callers can pass either a plain string or
/// an array of content blocks (text, images, `tool_result`, …).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MessageParam {
    /// Author of the turn.
    pub role: Role,
    /// Either a JSON string or an array of content-block objects.
    pub content: Value,
}

impl MessageParam {
    /// A `user` turn with plain-text content.
    pub fn user(text: impl Into<String>) -> Self {
        Self {
            role: Role::User,
            content: Value::String(text.into()),
        }
    }

    /// An `assistant` turn with plain-text content.
    pub fn assistant(text: impl Into<String>) -> Self {
        Self {
            role: Role::Assistant,
            content: Value::String(text.into()),
        }
    }
}

/// A tool definition the model may call.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tool {
    /// Tool name (what the model uses in `tool_use` blocks).
    pub name: String,
    /// Human-readable description shown to the model.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// JSON Schema for the tool's input.
    pub input_schema: Value,
}

/// Server-side fallback policy (the `fallbacks` request field).
///
/// Serialises to the string `"default"`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Fallbacks {
    /// Let the server re-route refusals and overloads to a fallback model.
    Default,
}

/// Everything needed for one call to the Messages API.
///
/// Build with [`CallClaudeOptions::new`], which turns on
/// [`Fallbacks::Default`]; chain the builder methods to override defaults.
#[derive(Debug, Clone)]
pub struct CallClaudeOptions {
    /// System prompt.
    pub system: String,
    /// Conversation so far (must start with a `user` turn).
    pub messages: Vec<MessageParam>,
    /// Model id; [`DEFAULT_MODEL`] when `None`.
    pub model: Option<String>,
    /// Tools the model may call; omitted from the request when `None`.
    pub tools: Option<Vec<Tool>>,
    /// Output token cap; [`DEFAULT_MAX_TOKENS`] when `None`.
    pub max_tokens: Option<u32>,
    /// Explicit API key; falls back to `ANTHROPIC_API_KEY` when `None`.
    pub api_key: Option<String>,
    /// Server-side fallback policy. `Some` also sends the beta header.
    pub fallbacks: Option<Fallbacks>,
}

impl CallClaudeOptions {
    /// Options with `fallbacks` set to [`Fallbacks::Default`] and every other
    /// optional field unset.
    pub fn new(system: impl Into<String>, messages: Vec<MessageParam>) -> Self {
        Self {
            system: system.into(),
            messages,
            model: None,
            tools: None,
            max_tokens: None,
            api_key: None,
            fallbacks: Some(Fallbacks::Default),
        }
    }

    /// Override the model id.
    #[must_use]
    pub fn model(mut self, model: impl Into<String>) -> Self {
        self.model = Some(model.into());
        self
    }

    /// Attach tool definitions.
    #[must_use]
    pub fn tools(mut self, tools: Vec<Tool>) -> Self {
        self.tools = Some(tools);
        self
    }

    /// Override the output token cap.
    #[must_use]
    pub fn max_tokens(mut self, max_tokens: u32) -> Self {
        self.max_tokens = Some(max_tokens);
        self
    }

    /// Supply the API key explicitly instead of reading the environment.
    #[must_use]
    pub fn api_key(mut self, api_key: impl Into<String>) -> Self {
        self.api_key = Some(api_key.into());
        self
    }

    /// Opt out of server-side fallbacks (drops the beta header and body field).
    #[must_use]
    pub fn without_fallbacks(mut self) -> Self {
        self.fallbacks = None;
        self
    }
}

/// One block of a response's `content` array.
///
/// Unknown block types (e.g. `thinking`) deserialise to
/// [`ContentBlock::Other`] instead of failing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ContentBlock {
    /// Plain text.
    Text {
        /// The text.
        text: String,
    },
    /// A request to invoke a tool.
    ToolUse {
        /// Unique id to echo back in the `tool_result`.
        id: String,
        /// Tool name.
        name: String,
        /// Tool input matching the tool's `input_schema`.
        input: Value,
    },
    /// Any block type this crate does not model.
    #[serde(other)]
    Other,
}

/// Why the model stopped generating.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StopReason {
    /// Natural end of the turn.
    EndTurn,
    /// Hit `max_tokens`.
    MaxTokens,
    /// Hit a custom stop sequence.
    StopSequence,
    /// The model wants to call a tool.
    ToolUse,
    /// Long-running turn paused; resume by sending the response back.
    PauseTurn,
    /// The model refused for safety reasons.
    Refusal,
    /// A stop reason this crate does not model.
    #[serde(other)]
    Other,
}

/// Token accounting for one call.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Usage {
    /// Tokens in the prompt.
    pub input_tokens: u64,
    /// Tokens generated.
    pub output_tokens: u64,
    /// Tokens written to the prompt cache, if caching was used.
    #[serde(default)]
    pub cache_creation_input_tokens: Option<u64>,
    /// Tokens served from the prompt cache, if caching was used.
    #[serde(default)]
    pub cache_read_input_tokens: Option<u64>,
}

/// A successful Messages API response (subset of fields).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Message {
    /// Message id (`msg_…`).
    pub id: String,
    /// Always `"message"`.
    #[serde(rename = "type")]
    pub kind: String,
    /// Always [`Role::Assistant`].
    pub role: Role,
    /// Model that produced the response.
    pub model: String,
    /// Response content blocks.
    pub content: Vec<ContentBlock>,
    /// Why generation stopped.
    pub stop_reason: Option<StopReason>,
    /// The custom stop sequence hit, if any.
    pub stop_sequence: Option<String>,
    /// Token accounting.
    pub usage: Usage,
}

impl Message {
    /// Concatenation of every [`ContentBlock::Text`] block, in order.
    pub fn text(&self) -> String {
        self.content
            .iter()
            .filter_map(|block| match block {
                ContentBlock::Text { text } => Some(text.as_str()),
                _ => None,
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hegel::TestCase;
    use hegel::extras::serde_json as json_gs;
    use hegel::generators as gs;

    #[test]
    fn fallbacks_serialises_as_default_string() {
        assert_eq!(
            serde_json::to_string(&Fallbacks::Default).unwrap(),
            "\"default\""
        );
        assert_eq!(
            serde_json::from_str::<Fallbacks>("\"default\"").unwrap(),
            Fallbacks::Default
        );
    }

    #[test]
    fn role_serialises_lowercase() {
        assert_eq!(serde_json::to_string(&Role::User).unwrap(), "\"user\"");
        assert_eq!(
            serde_json::to_string(&Role::Assistant).unwrap(),
            "\"assistant\""
        );
    }

    #[test]
    fn new_enables_fallbacks_and_builders_override() {
        let opts = CallClaudeOptions::new("sys", vec![MessageParam::user("hi")]);
        assert_eq!(opts.fallbacks, Some(Fallbacks::Default));
        assert!(opts.model.is_none() && opts.tools.is_none());
        assert!(opts.max_tokens.is_none() && opts.api_key.is_none());

        let opts = opts
            .model("m")
            .max_tokens(7)
            .api_key("k")
            .tools(vec![])
            .without_fallbacks();
        assert_eq!(opts.model.as_deref(), Some("m"));
        assert_eq!(opts.max_tokens, Some(7));
        assert_eq!(opts.api_key.as_deref(), Some("k"));
        assert_eq!(opts.tools.as_deref(), Some(&[][..]));
        assert_eq!(opts.fallbacks, None);
    }

    #[test]
    fn unknown_content_block_and_stop_reason_do_not_error() {
        let json = r#"{
            "id": "msg_1", "type": "message", "role": "assistant", "model": "m",
            "content": [
                {"type": "thinking", "thinking": "hmm", "signature": "abc"},
                {"type": "text", "text": "Hello"},
                {"type": "tool_use", "id": "toolu_1", "name": "do", "input": {"x": 1}},
                {"type": "text", "text": " world"}
            ],
            "stop_reason": "something_new",
            "stop_sequence": null,
            "usage": {"input_tokens": 3, "output_tokens": 4}
        }"#;
        let message: Message = serde_json::from_str(json).unwrap();
        assert_eq!(message.content.len(), 4);
        assert_eq!(message.content[0], ContentBlock::Other);
        assert_eq!(
            message.content[2],
            ContentBlock::ToolUse {
                id: "toolu_1".into(),
                name: "do".into(),
                input: serde_json::json!({"x": 1}),
            }
        );
        assert_eq!(message.stop_reason, Some(StopReason::Other));
        assert_eq!(message.text(), "Hello world");
        assert_eq!(message.usage.cache_read_input_tokens, None);
    }

    #[test]
    fn tool_omits_description_when_none() {
        let tool = Tool {
            name: "t".into(),
            description: None,
            input_schema: serde_json::json!({}),
        };
        assert_eq!(
            serde_json::to_string(&tool).unwrap(),
            r#"{"name":"t","input_schema":{}}"#
        );
    }

    // Generators for every type that derives both Serialize and Deserialize.
    // Each draws its fields over their whole domain, enum variants included.

    #[hegel::composite]
    fn role(tc: &TestCase) -> Role {
        tc.draw(gs::sampled_from(&[Role::User, Role::Assistant]))
    }

    #[hegel::composite]
    fn message_param(tc: &TestCase) -> MessageParam {
        MessageParam {
            role: tc.draw(role()),
            content: tc.draw(json_gs::values()),
        }
    }

    #[hegel::composite]
    fn tool(tc: &TestCase) -> Tool {
        Tool {
            name: tc.draw(gs::text()),
            description: tc.draw(gs::optional(gs::text())),
            input_schema: tc.draw(json_gs::values()),
        }
    }

    #[hegel::composite]
    fn fallbacks(tc: &TestCase) -> Fallbacks {
        tc.draw(gs::sampled_from(&[Fallbacks::Default]))
    }

    #[hegel::composite]
    fn content_block(tc: &TestCase) -> ContentBlock {
        match tc.draw(gs::integers::<u8>().max_value(2)) {
            0 => ContentBlock::Text {
                text: tc.draw(gs::text()),
            },
            1 => ContentBlock::ToolUse {
                id: tc.draw(gs::text()),
                name: tc.draw(gs::text()),
                input: tc.draw(json_gs::values()),
            },
            _ => ContentBlock::Other,
        }
    }

    #[hegel::composite]
    fn stop_reason(tc: &TestCase) -> StopReason {
        tc.draw(gs::sampled_from(&[
            StopReason::EndTurn,
            StopReason::MaxTokens,
            StopReason::StopSequence,
            StopReason::ToolUse,
            StopReason::PauseTurn,
            StopReason::Refusal,
            StopReason::Other,
        ]))
    }

    #[hegel::composite]
    fn usage(tc: &TestCase) -> Usage {
        Usage {
            input_tokens: tc.draw(gs::integers::<u64>()),
            output_tokens: tc.draw(gs::integers::<u64>()),
            cache_creation_input_tokens: tc.draw(gs::optional(gs::integers::<u64>())),
            cache_read_input_tokens: tc.draw(gs::optional(gs::integers::<u64>())),
        }
    }

    #[hegel::composite]
    fn message(tc: &TestCase) -> Message {
        Message {
            id: tc.draw(gs::text()),
            kind: tc.draw(gs::text()),
            role: tc.draw(role()),
            model: tc.draw(gs::text()),
            content: tc.draw(gs::vecs(content_block()).max_size(8)),
            stop_reason: tc.draw(gs::optional(stop_reason())),
            stop_sequence: tc.draw(gs::optional(gs::text())),
            usage: tc.draw(usage()),
        }
    }

    fn assert_round_trips<T>(value: &T)
    where
        T: Serialize + serde::de::DeserializeOwned + PartialEq + std::fmt::Debug,
    {
        let json = serde_json::to_value(value).unwrap();
        assert_eq!(&serde_json::from_value::<T>(json).unwrap(), value);
    }

    #[hegel::test]
    fn prop_role_round_trips(tc: TestCase) {
        assert_round_trips(&tc.draw(role()));
    }

    #[hegel::test]
    fn prop_message_param_round_trips(tc: TestCase) {
        assert_round_trips(&tc.draw(message_param()));
    }

    #[hegel::test]
    fn prop_tool_round_trips(tc: TestCase) {
        assert_round_trips(&tc.draw(tool()));
    }

    #[hegel::test]
    fn prop_fallbacks_round_trips(tc: TestCase) {
        assert_round_trips(&tc.draw(fallbacks()));
    }

    #[hegel::test]
    fn prop_content_block_round_trips(tc: TestCase) {
        assert_round_trips(&tc.draw(content_block()));
    }

    #[hegel::test]
    fn prop_stop_reason_round_trips(tc: TestCase) {
        assert_round_trips(&tc.draw(stop_reason()));
    }

    #[hegel::test]
    fn prop_usage_round_trips(tc: TestCase) {
        assert_round_trips(&tc.draw(usage()));
    }

    #[hegel::test]
    fn prop_message_round_trips(tc: TestCase) {
        assert_round_trips(&tc.draw(message()));
    }

    #[hegel::test]
    fn prop_message_deserialise_never_panics(tc: TestCase) {
        let text = tc.draw(gs::text());
        let _ = serde_json::from_str::<Message>(&text);
        let value = tc.draw(json_gs::values());
        let _ = serde_json::from_value::<Message>(value);
    }
}
