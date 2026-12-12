//! Golden test framework for LLM regression testing

use crate::error::Error;
use crate::models::{AssertionResult, GoldenTest, GoldenTestResult, GoldenTestSummary};
use chrono::Utc;
use std::fs;
use std::path::{Path, PathBuf};

/// Load a single golden test from a JSON file
pub fn load_test(path: &Path) -> Result<GoldenTest, Error> {
    let content = fs::read_to_string(path).map_err(Error::Io)?;

    let test: GoldenTest = serde_json::from_str(&content).map_err(Error::Json)?;

    Ok(test)
}

/// Load all golden tests from a directory (recursively)
pub fn load_tests_from_dir(dir: &Path) -> Result<Vec<(PathBuf, GoldenTest)>, Error> {
    let mut tests = Vec::new();

    if !dir.exists() {
        return Err(Error::Io(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            format!("Directory not found: {}", dir.display()),
        )));
    }

    visit_dirs(dir, &mut tests)?;

    Ok(tests)
}

/// Recursively visit directories and load JSON test files
fn visit_dirs(dir: &Path, tests: &mut Vec<(PathBuf, GoldenTest)>) -> Result<(), Error> {
    if dir.is_dir() {
        let entries = fs::read_dir(dir).map_err(Error::Io)?;

        for entry in entries {
            let entry = entry.map_err(Error::Io)?;
            let path = entry.path();

            if path.is_dir() {
                visit_dirs(&path, tests)?;
            } else if path.extension().and_then(|s| s.to_str()) == Some("json") {
                match load_test(&path) {
                    Ok(test) => tests.push((path, test)),
                    Err(e) => {
                        eprintln!(
                            "Warning: Failed to load test from {}: {}",
                            path.display(),
                            e
                        );
                    }
                }
            }
        }
    }

    Ok(())
}

/// Validate assertions for a test result
pub fn validate_assertions(
    test: &GoldenTest,
    actual_output: &str,
    actual_latency_ms: Option<f64>,
    actual_cost_usd: Option<f64>,
    actual_tokens: Option<i64>,
) -> Vec<AssertionResult> {
    let mut results = Vec::new();

    // Check output_contains assertions
    for expected in &test.assertions.output_contains {
        let passed = actual_output.contains(expected);
        results.push(AssertionResult {
            assertion_type: "output_contains".to_string(),
            passed,
            expected: expected.clone(),
            actual: if passed {
                format!("Found '{}' in output", expected)
            } else {
                format!("'{}' not found in output", expected)
            },
            message: if !passed {
                Some(format!("Expected output to contain '{}'", expected))
            } else {
                None
            },
        });
    }

    // Check output_not_contains assertions
    for unexpected in &test.assertions.output_not_contains {
        let passed = !actual_output.contains(unexpected);
        results.push(AssertionResult {
            assertion_type: "output_not_contains".to_string(),
            passed,
            expected: format!("Output should not contain '{}'", unexpected),
            actual: if passed {
                format!("'{}' not found in output", unexpected)
            } else {
                format!("Found '{}' in output", unexpected)
            },
            message: if !passed {
                Some(format!("Expected output to NOT contain '{}'", unexpected))
            } else {
                None
            },
        });
    }

    // Check max_latency_ms assertion
    if let Some(max_latency) = test.assertions.max_latency_ms {
        if let Some(latency) = actual_latency_ms {
            let passed = latency <= max_latency;
            results.push(AssertionResult {
                assertion_type: "max_latency_ms".to_string(),
                passed,
                expected: format!("<= {} ms", max_latency),
                actual: format!("{} ms", latency),
                message: if !passed {
                    Some(format!(
                        "Latency {} ms exceeds maximum {} ms",
                        latency, max_latency
                    ))
                } else {
                    None
                },
            });
        }
    }

    // Check max_cost_usd assertion
    if let Some(max_cost) = test.assertions.max_cost_usd {
        if let Some(cost) = actual_cost_usd {
            let passed = cost <= max_cost;
            results.push(AssertionResult {
                assertion_type: "max_cost_usd".to_string(),
                passed,
                expected: format!("<= ${}", max_cost),
                actual: format!("${}", cost),
                message: if !passed {
                    Some(format!("Cost ${} exceeds maximum ${}", cost, max_cost))
                } else {
                    None
                },
            });
        }
    }

    // Check max_tokens assertion
    if let Some(max_tokens) = test.assertions.max_tokens {
        if let Some(tokens) = actual_tokens {
            let passed = tokens <= max_tokens;
            results.push(AssertionResult {
                assertion_type: "max_tokens".to_string(),
                passed,
                expected: format!("<= {} tokens", max_tokens),
                actual: format!("{} tokens", tokens),
                message: if !passed {
                    Some(format!(
                        "Token count {} exceeds maximum {}",
                        tokens, max_tokens
                    ))
                } else {
                    None
                },
            });
        }
    }

    // TODO: Implement semantic similarity check (min_similarity)
    // This would require an embedding model or similarity comparison library

    // TODO: Implement custom eval functions
    // This would require a plugin system or eval function registry

    results
}

/// LLM client trait for test execution
#[async_trait::async_trait]
pub trait LLMClient: Send + Sync {
    async fn execute(
        &self,
        prompt: &str,
        model: &str,
        temperature: Option<f64>,
        max_tokens: Option<i64>,
    ) -> Result<(String, f64, f64, i64), Error>;
}

/// Simple OpenAI-compatible HTTP client
pub struct OpenAIClient {
    api_key: String,
    base_url: String,
    client: reqwest::Client,
}

impl OpenAIClient {
    pub fn new(api_key: String) -> Self {
        Self {
            api_key,
            base_url: "https://api.openai.com/v1".to_string(),
            client: reqwest::Client::new(),
        }
    }

    pub fn with_base_url(api_key: String, base_url: String) -> Self {
        Self {
            api_key,
            base_url,
            client: reqwest::Client::new(),
        }
    }
}

#[async_trait::async_trait]
impl LLMClient for OpenAIClient {
    async fn execute(
        &self,
        prompt: &str,
        model: &str,
        temperature: Option<f64>,
        max_tokens: Option<i64>,
    ) -> Result<(String, f64, f64, i64), Error> {
        use std::time::Instant;

        let start = Instant::now();

        let mut body = serde_json::json!({
            "model": model,
            "messages": [
                {"role": "user", "content": prompt}
            ]
        });

        if let Some(temp) = temperature {
            body["temperature"] = serde_json::json!(temp);
        }
        if let Some(max_tok) = max_tokens {
            body["max_tokens"] = serde_json::json!(max_tok);
        }

        let response = self
            .client
            .post(format!("{}/chat/completions", self.base_url))
            .header("Authorization", format!("Bearer {}", self.api_key))
            .header("Content-Type", "application/json")
            .json(&body)
            .send()
            .await
            .map_err(Error::Network)?;

        let latency_ms = start.elapsed().as_secs_f64() * 1000.0;

        if !response.status().is_success() {
            let status = response.status();
            let error_text = response.text().await.unwrap_or_default();
            return Err(Error::General(format!(
                "API error {}: {}",
                status, error_text
            )));
        }

        let json: serde_json::Value = response.json().await.map_err(Error::Network)?;

        let output = json["choices"][0]["message"]["content"]
            .as_str()
            .ok_or_else(|| Error::General("No content in response".to_string()))?
            .to_string();

        let prompt_tokens = json["usage"]["prompt_tokens"].as_i64().unwrap_or(0);
        let completion_tokens = json["usage"]["completion_tokens"].as_i64().unwrap_or(0);
        let total_tokens = json["usage"]["total_tokens"].as_i64().unwrap_or(0);

        // Estimate cost (rough approximation for gpt-3.5-turbo)
        let cost_usd = match model {
            m if m.contains("gpt-4") => {
                (prompt_tokens as f64 * 0.00003) + (completion_tokens as f64 * 0.00006)
            }
            _ => {
                // gpt-3.5-turbo pricing
                (prompt_tokens as f64 * 0.0000015) + (completion_tokens as f64 * 0.000002)
            }
        };

        Ok((output, latency_ms, cost_usd, total_tokens))
    }
}

/// Execute a golden test with an LLM client
pub async fn execute_test(
    test: &GoldenTest,
    client: &dyn LLMClient,
) -> Result<GoldenTestResult, Error> {
    let (output, latency_ms, cost_usd, tokens) = client
        .execute(
            &test.input.prompt,
            &test.input.model,
            test.input.temperature,
            test.input.max_tokens,
        )
        .await?;

    let assertions = validate_assertions(
        test,
        &output,
        Some(latency_ms),
        Some(cost_usd),
        Some(tokens),
    );

    Ok(create_test_result(
        test.name.clone(),
        assertions,
        output,
        Some(latency_ms),
        Some(cost_usd),
        Some(tokens),
        None, // trace_id will be added when integrated with collector
    ))
}

/// Execute multiple golden tests in parallel
pub async fn execute_tests(
    tests: Vec<GoldenTest>,
    client: &dyn LLMClient,
    concurrency: usize,
) -> Vec<GoldenTestResult> {
    use futures::stream::{self, StreamExt};

    stream::iter(tests)
        .map(|test| async move {
            match execute_test(&test, client).await {
                Ok(result) => result,
                Err(e) => {
                    // Create a failed result on error
                    GoldenTestResult {
                        test_name: test.name.clone(),
                        passed: false,
                        assertions: vec![AssertionResult {
                            assertion_type: "execution".to_string(),
                            passed: false,
                            expected: "Test execution".to_string(),
                            actual: format!("Error: {}", e),
                            message: Some(format!("Failed to execute test: {}", e)),
                        }],
                        actual_output: String::new(),
                        actual_latency_ms: None,
                        actual_cost_usd: None,
                        actual_tokens: None,
                        trace_id: None,
                        timestamp: Utc::now(),
                    }
                }
            }
        })
        .buffer_unordered(concurrency)
        .collect()
        .await
}

/// Create a test result from assertions
pub fn create_test_result(
    test_name: String,
    assertions: Vec<AssertionResult>,
    actual_output: String,
    actual_latency_ms: Option<f64>,
    actual_cost_usd: Option<f64>,
    actual_tokens: Option<i64>,
    trace_id: Option<String>,
) -> GoldenTestResult {
    let passed = assertions.iter().all(|a| a.passed);

    GoldenTestResult {
        test_name,
        passed,
        assertions,
        actual_output,
        actual_latency_ms,
        actual_cost_usd,
        actual_tokens,
        trace_id,
        timestamp: Utc::now(),
    }
}

/// Create a test summary from multiple results
pub fn create_test_summary(results: Vec<GoldenTestResult>, duration_ms: f64) -> GoldenTestSummary {
    let total_tests = results.len();
    let passed_tests = results.iter().filter(|r| r.passed).count();
    let failed_tests = total_tests - passed_tests;

    GoldenTestSummary {
        total_tests,
        passed_tests,
        failed_tests,
        results,
        duration_ms,
        timestamp: Utc::now(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{GoldenTestAssertions, GoldenTestInput};

    #[test]
    fn test_validate_output_contains() {
        let test = GoldenTest {
            name: "test".to_string(),
            version: "1.0".to_string(),
            description: "".to_string(),
            input: GoldenTestInput {
                prompt: "test".to_string(),
                model: "gpt-3.5-turbo".to_string(),
                temperature: None,
                max_tokens: None,
                parameters: std::collections::HashMap::new(),
            },
            assertions: GoldenTestAssertions {
                output_contains: vec!["hello".to_string()],
                ..Default::default()
            },
            expected_output: "hello world".to_string(),
            tags: vec![],
        };

        let results = validate_assertions(&test, "hello world", None, None, None);
        assert_eq!(results.len(), 1);
        assert!(results[0].passed);
    }

    #[test]
    fn test_validate_max_latency() {
        let test = GoldenTest {
            name: "test".to_string(),
            version: "1.0".to_string(),
            description: "".to_string(),
            input: GoldenTestInput {
                prompt: "test".to_string(),
                model: "gpt-3.5-turbo".to_string(),
                temperature: None,
                max_tokens: None,
                parameters: std::collections::HashMap::new(),
            },
            assertions: GoldenTestAssertions {
                max_latency_ms: Some(1000.0),
                ..Default::default()
            },
            expected_output: "test".to_string(),
            tags: vec![],
        };

        // Test passing case
        let results = validate_assertions(&test, "test output", Some(500.0), None, None);
        assert_eq!(results.len(), 1);
        assert!(results[0].passed);

        // Test failing case
        let results = validate_assertions(&test, "test output", Some(1500.0), None, None);
        assert_eq!(results.len(), 1);
        assert!(!results[0].passed);
    }
}
