//! LLM Observability Media Processing
//!
//! This module provides LLM observability-specific content processing for:
//! - Prompt content analysis (text extraction, token counting, cost estimation)
//! - Response content analysis (structure, quality, formatting)
//! - Embedding visualization data
//! - Multimodal content processing (text + images for vision models)

use crate::error::Error;
use serde::{Deserialize, Serialize};

/// LLM observability content types
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum ObservabilityContentType {
    /// Text prompt/response
    Text,
    /// Image content (for vision models)
    Image,
    /// Document content (PDF, etc.)
    Document,
    /// Structured data (JSON, XML, etc.)
    StructuredData,
    /// Embedding data
    Embedding,
    /// Multimodal content (text + images)
    Multimodal,
}

/// Observability processing options
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ObservabilityOptions {
    /// Whether to extract text for token counting
    pub extract_text: bool,
    /// Whether to calculate token counts
    pub calculate_tokens: bool,
    /// Whether to estimate costs
    pub estimate_costs: bool,
    /// Model name for token counting
    pub model_name: Option<String>,
    /// Whether to detect PII
    pub detect_pii: bool,
    /// Whether to analyze content structure
    pub analyze_structure: bool,
    /// Maximum file size
    pub max_file_size: Option<u64>,
}

impl Default for ObservabilityOptions {
    fn default() -> Self {
        Self {
            extract_text: true,
            calculate_tokens: true,
            estimate_costs: true,
            model_name: Some("gpt-4".to_string()),
            detect_pii: true,
            analyze_structure: true,
            max_file_size: Some(10 * 1024 * 1024), // 10MB
        }
    }
}

/// Observability processing result
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ObservabilityResult {
    /// Content type
    pub content_type: ObservabilityContentType,
    /// Extracted text (if applicable)
    pub extracted_text: Option<String>,
    /// Token count estimate
    pub token_count: Option<u32>,
    /// Cost estimate in USD
    pub cost_estimate: Option<f64>,
    /// Content structure analysis
    pub structure: Option<ContentStructure>,
    /// PII detection results
    pub pii_detection: Option<PiiResult>,
    /// Processing metadata
    pub metadata: ProcessingMetadata,
}

/// Content structure analysis
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContentStructure {
    /// Content complexity (0-1)
    pub complexity: f64,
    /// Number of elements
    pub element_count: u32,
    /// Average element size
    pub avg_element_size: f64,
    /// Detected language
    pub language: Option<String>,
}

/// PII detection result
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PiiResult {
    /// Whether PII was detected
    pub has_pii: bool,
    /// Types of PII found
    pub pii_types: Vec<String>,
    /// Confidence score (0-1)
    pub confidence: f64,
}

/// Processing metadata
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProcessingMetadata {
    /// File size in bytes
    pub file_size: u64,
    /// Processing time in ms
    pub processing_time_ms: u64,
    /// Model used for analysis
    pub model_used: Option<String>,
    /// Processing errors
    pub errors: Vec<String>,
}

/// LLM Observability Processor
pub struct ObservabilityProcessor;

impl Default for ObservabilityProcessor {
    fn default() -> Self {
        Self::new()
    }
}

impl ObservabilityProcessor {
    /// Create a new observability processor
    pub fn new() -> Self {
        Self
    }

    /// Process content for LLM observability
    pub async fn process_content(
        &self,
        data: &[u8],
        content_type: &str,
        options: &ObservabilityOptions,
    ) -> Result<ObservabilityResult, Error> {
        let start_time = std::time::Instant::now();

        // Validate file size
        if let Some(max_size) = options.max_file_size {
            if data.len() as u64 > max_size {
                return Err(Error::General(format!(
                    "Content size {} exceeds maximum {} bytes",
                    data.len(),
                    max_size
                )));
            }
        }

        // Detect content type
        let observability_type = self.detect_content_type(data, content_type)?;

        // Extract text if needed
        let extracted_text = if options.extract_text {
            self.extract_text_content(data, &observability_type)
                .await
                .ok()
        } else {
            None
        };

        // Calculate token count
        let token_count = if options.calculate_tokens {
            self.calculate_token_count(&extracted_text, &options.model_name)
                .await
                .ok()
        } else {
            None
        };

        // Estimate cost
        let cost_estimate = if options.estimate_costs {
            self.estimate_cost(&token_count, &options.model_name)
                .await
                .ok()
        } else {
            None
        };

        // Analyze structure
        let structure = if options.analyze_structure {
            self.analyze_content_structure(data, &observability_type)
                .await
                .ok()
        } else {
            None
        };

        // Detect PII
        let pii_detection = if options.detect_pii {
            self.detect_pii(&extracted_text).await.ok()
        } else {
            None
        };

        let processing_time = start_time.elapsed();

        Ok(ObservabilityResult {
            content_type: observability_type,
            extracted_text,
            token_count,
            cost_estimate,
            structure,
            pii_detection,
            metadata: ProcessingMetadata {
                file_size: data.len() as u64,
                processing_time_ms: processing_time.as_millis() as u64,
                model_used: options.model_name.clone(),
                errors: Vec::new(),
            },
        })
    }

    /// Detect content type for observability
    fn detect_content_type(
        &self,
        data: &[u8],
        content_type: &str,
    ) -> Result<ObservabilityContentType, Error> {
        // Check MIME type first
        match content_type.to_lowercase().as_str() {
            "text/plain" | "text/markdown" | "text/html" => Ok(ObservabilityContentType::Text),
            "image/jpeg" | "image/png" | "image/webp" | "image/gif" => {
                Ok(ObservabilityContentType::Image)
            }
            "application/pdf"
            | "application/msword"
            | "application/vnd.openxmlformats-officedocument.wordprocessingml.document" => {
                Ok(ObservabilityContentType::Document)
            }
            "application/json" | "application/xml" | "text/csv" => {
                Ok(ObservabilityContentType::StructuredData)
            }
            _ => {
                // Try to detect from content
                if data.len() >= 4 {
                    match &data[0..4] {
                        [0xFF, 0xD8, 0xFF, _] | [0x89, 0x50, 0x4E, 0x47] => {
                            Ok(ObservabilityContentType::Image)
                        }
                        [0x25, 0x50, 0x44, 0x46] => Ok(ObservabilityContentType::Document),
                        [0x7B, _, _, _] | [0x5B, _, _, _] => {
                            Ok(ObservabilityContentType::StructuredData)
                        } // JSON
                        _ => {
                            // Try to decode as text
                            if let Ok(text) =
                                String::from_utf8(data[0..data.len().min(1024)].to_vec())
                            {
                                if text.chars().all(|c| {
                                    c.is_ascii()
                                        && (c.is_alphanumeric()
                                            || c.is_whitespace()
                                            || c.is_ascii_punctuation())
                                }) {
                                    Ok(ObservabilityContentType::Text)
                                } else {
                                    Ok(ObservabilityContentType::Document)
                                }
                            } else {
                                Ok(ObservabilityContentType::Document)
                            }
                        }
                    }
                } else {
                    Ok(ObservabilityContentType::Text) // Default to text for small content
                }
            }
        }
    }

    /// Extract text content from various formats
    async fn extract_text_content(
        &self,
        data: &[u8],
        content_type: &ObservabilityContentType,
    ) -> Result<String, Error> {
        match content_type {
            ObservabilityContentType::Text => String::from_utf8(data.to_vec())
                .map_err(|e| Error::General(format!("Invalid UTF-8 text: {}", e))),
            ObservabilityContentType::Image => {
                // For images, we would use OCR in a real implementation
                // For now, return a placeholder
                Ok("Image content detected - OCR not implemented".to_string())
            }
            ObservabilityContentType::Document => {
                // For documents, we would use document parsing libraries
                // For now, try to extract text from the raw data
                String::from_utf8(data.to_vec())
                    .map_err(|_| Error::General("Document parsing not implemented".to_string()))
            }
            ObservabilityContentType::StructuredData => {
                // For structured data, extract the text representation
                String::from_utf8(data.to_vec())
                    .map_err(|e| Error::General(format!("Invalid structured data: {}", e)))
            }
            ObservabilityContentType::Embedding => {
                Ok("Embedding data - text extraction not applicable".to_string())
            }
            ObservabilityContentType::Multimodal => {
                Ok("Multimodal content - text extraction partial".to_string())
            }
        }
    }

    /// Calculate token count for text content
    async fn calculate_token_count(
        &self,
        text: &Option<String>,
        model_name: &Option<String>,
    ) -> Result<u32, Error> {
        if let Some(text_content) = text {
            // Simple token estimation (rough approximation)
            // In a real implementation, we would use proper tokenizers for each model
            let model = model_name.as_deref().unwrap_or("gpt-4");

            let estimated_tokens = match model {
                "gpt-4" | "gpt-4-turbo" => {
                    // GPT-4: ~4 characters per token
                    (text_content.len() as f32 / 4.0).ceil() as u32
                }
                "gpt-3.5-turbo" => {
                    // GPT-3.5: ~3.5 characters per token
                    (text_content.len() as f32 / 3.5).ceil() as u32
                }
                "claude-3" => {
                    // Claude: ~3 characters per token
                    (text_content.len() as f32 / 3.0).ceil() as u32
                }
                _ => {
                    // Default: ~4 characters per token
                    (text_content.len() as f32 / 4.0).ceil() as u32
                }
            };

            Ok(estimated_tokens)
        } else {
            Ok(0)
        }
    }

    /// Estimate cost based on token count and model
    async fn estimate_cost(
        &self,
        token_count: &Option<u32>,
        model_name: &Option<String>,
    ) -> Result<f64, Error> {
        if let Some(tokens) = token_count {
            let model = model_name.as_deref().unwrap_or("gpt-4");

            // Pricing per 1K tokens (as of 2024)
            let cost_per_1k_tokens = match model {
                "gpt-4" => 0.03,          // $0.03 per 1K input tokens
                "gpt-4-turbo" => 0.01,    // $0.01 per 1K input tokens
                "gpt-3.5-turbo" => 0.001, // $0.001 per 1K input tokens
                "claude-3" => 0.015,      // $0.015 per 1K input tokens
                _ => 0.01,                // Default pricing
            };

            let cost = (*tokens as f64 / 1000.0) * cost_per_1k_tokens;
            Ok(cost)
        } else {
            Ok(0.0)
        }
    }

    /// Analyze content structure
    async fn analyze_content_structure(
        &self,
        data: &[u8],
        content_type: &ObservabilityContentType,
    ) -> Result<ContentStructure, Error> {
        let complexity = match content_type {
            ObservabilityContentType::Text => {
                // Analyze text complexity
                if let Ok(text) = String::from_utf8(data.to_vec()) {
                    let words: Vec<&str> = text.split_whitespace().collect();
                    let avg_word_length =
                        words.iter().map(|w| w.len()).sum::<usize>() as f64 / words.len() as f64;
                    let sentence_count = text.split('.').count() as f64;
                    let avg_sentence_length = words.len() as f64 / sentence_count.max(1.0);

                    // Simple complexity score based on word length and sentence structure
                    (avg_word_length / 10.0).min(1.0) * (avg_sentence_length / 20.0).min(1.0)
                } else {
                    0.5 // Default complexity
                }
            }
            ObservabilityContentType::Image => 0.7, // Images are generally more complex
            ObservabilityContentType::Document => 0.8, // Documents are complex
            ObservabilityContentType::StructuredData => 0.6, // Structured data is moderately complex
            ObservabilityContentType::Embedding => 0.9,      // Embeddings are highly complex
            ObservabilityContentType::Multimodal => 0.8,     // Multimodal is complex
        };

        Ok(ContentStructure {
            complexity,
            element_count: 1, // Simplified
            avg_element_size: data.len() as f64,
            language: Some("en".to_string()), // Simplified - would use language detection
        })
    }

    /// Detect PII in text content
    async fn detect_pii(&self, text: &Option<String>) -> Result<PiiResult, Error> {
        if let Some(text_content) = text {
            let mut pii_types = Vec::new();
            let mut confidence: f64 = 0.0;

            // Simple PII detection patterns
            if text_content.contains("@") && text_content.contains(".") {
                pii_types.push("email".to_string());
                confidence += 0.8;
            }

            if text_content.chars().any(|c| c.is_numeric()) && text_content.len() > 10 {
                // Simple phone number detection
                let digit_count = text_content.chars().filter(|c| c.is_numeric()).count();
                if digit_count >= 10 {
                    pii_types.push("phone".to_string());
                    confidence += 0.6;
                }
            }

            // Simple SSN detection (US format)
            if text_content.contains("###-##-####")
                || text_content.matches(char::is_numeric).count() >= 9
            {
                pii_types.push("ssn".to_string());
                confidence += 0.9;
            }

            Ok(PiiResult {
                has_pii: !pii_types.is_empty(),
                pii_types,
                confidence: confidence.min(1.0),
            })
        } else {
            Ok(PiiResult {
                has_pii: false,
                pii_types: Vec::new(),
                confidence: 0.0,
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_text_processing() {
        let processor = ObservabilityProcessor::new();
        let options = ObservabilityOptions::default();

        let text_data = b"Hello, this is a test prompt for the LLM.";
        let result = processor
            .process_content(text_data, "text/plain", &options)
            .await
            .unwrap();

        assert_eq!(result.content_type, ObservabilityContentType::Text);
        assert!(result.extracted_text.is_some());
        assert!(result.token_count.is_some());
        assert!(result.cost_estimate.is_some());
    }

    #[tokio::test]
    async fn test_image_processing() {
        let processor = ObservabilityProcessor::new();
        let options = ObservabilityOptions::default();

        // Simple test image data
        let image_data = [0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x10, 0x4A, 0x46];
        let result = processor
            .process_content(&image_data, "image/jpeg", &options)
            .await
            .unwrap();

        assert_eq!(result.content_type, ObservabilityContentType::Image);
    }

    #[tokio::test]
    async fn test_pii_detection() {
        let processor = ObservabilityProcessor::new();
        let options = ObservabilityOptions::default();

        let pii_data = b"My email is test@example.com and my phone is 555-123-4567";
        let result = processor
            .process_content(pii_data, "text/plain", &options)
            .await
            .unwrap();

        assert!(result.pii_detection.is_some());
        let pii = result.pii_detection.unwrap();
        assert!(pii.has_pii);
        assert!(pii.pii_types.contains(&"email".to_string()));
    }
}
