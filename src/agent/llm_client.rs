// SPEC-HAL-318: OpenAI-compatible LLM HTTP client.
//
// Sync client using ureq. Supports chat completions with
// conversation history. Handles connection errors gracefully.

use serde_json::Value;

/// Client for OpenAI-compatible chat completion APIs (LM Studio, Ollama, etc).
pub struct LlmClient {
    url: String,
    temperature: f32,
    max_tokens: u32,
}

impl LlmClient {
    pub fn new(url: &str, temperature: f32, max_tokens: u32) -> Self {
        Self {
            url: url.to_string(),
            temperature,
            max_tokens,
        }
    }

    /// Verify the LLM server is reachable. Returns model name if available.
    pub fn check_connection(&self) -> Result<String, String> {
        let base = self
            .url
            .trim_end_matches("/chat/completions")
            .trim_end_matches('/');
        let models_url = format!("{}/models", base);

        match ureq::get(&models_url).call() {
            Ok(mut resp) => {
                let body: Value = resp.body_mut().read_json().unwrap_or_default();
                let model_name = body
                    .get("data")
                    .and_then(|d| d.as_array())
                    .and_then(|arr| arr.first())
                    .and_then(|m| m.get("id"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("unknown")
                    .to_string();
                Ok(model_name)
            }
            Err(e) => Err(format!("Cannot reach LLM server: {}", e)),
        }
    }

    /// Send a chat completion request. Returns the assistant's response text.
    pub fn chat(&self, messages: &[Value]) -> Result<String, String> {
        let body = serde_json::json!({
            "messages": messages,
            "temperature": self.temperature,
            "max_tokens": self.max_tokens,
            "stream": false,
        });

        match ureq::post(&self.url)
            .header("Content-Type", "application/json")
            .send_json(&body)
        {
            Ok(mut resp) => {
                let json: Value = resp
                    .body_mut()
                    .read_json()
                    .map_err(|e| format!("Failed to parse LLM response: {}", e))?;
                json.get("choices")
                    .and_then(|c| c.get(0))
                    .and_then(|c| c.get("message"))
                    .and_then(|m| m.get("content"))
                    .and_then(|c| c.as_str())
                    .map(|s| s.to_string())
                    .ok_or_else(|| "LLM response missing choices[0].message.content".to_string())
            }
            Err(e) => Err(format!("LLM API error: {}", e)),
        }
    }
}
