// Relevance Evaluator Plugin
// Evaluates how relevant the LLM output is to the input prompt

// Plugin configuration
fn config() {
    #{
        name: "eval_relevance",
        description: "Evaluates output relevance to input prompt",
        version: "1.0.0",
        hooks: ["before_observation_store"],
        component: "llm",
        enabled: true,
        category: "evaluation"
    }
}

// Helper function to extract keywords from text
fn extract_keywords(text) {
    // Common stop words to filter out
    let stop_words = [
        "the", "is", "at", "which", "on", "a", "an", "and", "or", "but",
        "in", "with", "to", "for", "of", "as", "by", "from", "up", "about",
        "into", "through", "during", "before", "after", "above", "below",
        "between", "under", "again", "further", "then", "once", "here", "there",
        "when", "where", "why", "how", "all", "both", "each", "few", "more",
        "most", "other", "some", "such", "no", "nor", "not", "only", "own",
        "same", "so", "than", "too", "very", "can", "will", "just", "should",
        "now", "i", "you", "he", "she", "it", "we", "they", "them", "their",
        "what", "which", "who", "whom", "this", "that", "am", "are", "was",
        "were", "be", "been", "being", "have", "has", "had", "do", "does", "did"
    ];

    let lower_text = text.to_lower();
    let keywords = [];

    // Simple word extraction (split by spaces and punctuation)
    let words = lower_text.split(" ");

    for word in words {
        // Clean word from punctuation
        let clean_word = word.trim();
        clean_word = clean_word.replace(".", "");
        clean_word = clean_word.replace(",", "");
        clean_word = clean_word.replace("!", "");
        clean_word = clean_word.replace("?", "");
        clean_word = clean_word.replace(";", "");
        clean_word = clean_word.replace(":", "");
        clean_word = clean_word.replace("\"", "");
        clean_word = clean_word.replace("'", "");

        // Only include words longer than 3 characters and not stop words
        if clean_word.len() > 3 {
            let is_stop_word = false;
            for stop_word in stop_words {
                if clean_word == stop_word {
                    is_stop_word = true;
                    break;
                }
            }

            if !is_stop_word && !keywords.contains(clean_word) {
                keywords.push(clean_word);
            }
        }
    }

    return keywords;
}

// Calculate keyword overlap between input and output
fn calculate_keyword_overlap(input_keywords, output_keywords) {
    if input_keywords.len() == 0 {
        return 0.0;
    }

    let matched = 0;

    for input_kw in input_keywords {
        for output_kw in output_keywords {
            if input_kw == output_kw {
                matched += 1;
                break;
            }
        }
    }

    return matched.to_float() / input_keywords.len().to_float();
}

// Check if output addresses the input question/request
fn addresses_input(input, output) {
    let lower_input = input.to_lower();
    let lower_output = output.to_lower();

    // Question indicators in input
    let question_words = ["how", "what", "when", "where", "why", "who", "which", "can", "does", "is"];
    let has_question = false;

    for qword in question_words {
        if lower_input.contains(qword) {
            has_question = true;
            break;
        }
    }

    if has_question {
        // Check if output provides an answer (not just echoing the question)
        // Look for answer indicators
        let answer_indicators = ["because", "due to", "result", "means", "indicates", "answer"];

        for indicator in answer_indicators {
            if lower_output.contains(indicator) {
                return true;
            }
        }

        // If no explicit indicators, check if output is substantive (longer than input)
        if output.len() > input.len() * 0.5 {
            return true;
        }

        return false;
    }

    // For non-questions, check if output expands on the input
    return output.len() > 10;
}

// Calculate relevance score
fn calculate_relevance_score(input, output) {
    if input.len() == 0 || output.len() == 0 {
        return 0.0;
    }

    let score = 0.0;

    // Component 1: Keyword overlap (40% weight)
    let input_keywords = extract_keywords(input);
    let output_keywords = extract_keywords(output);
    let keyword_overlap = calculate_keyword_overlap(input_keywords, output_keywords);
    score += keyword_overlap * 0.4;

    // Component 2: Addresses input (30% weight)
    if addresses_input(input, output) {
        score += 0.3;
    }

    // Component 3: Appropriate response length (30% weight)
    let length_ratio = output.len().to_float() / input.len().to_float();
    if length_ratio >= 0.5 && length_ratio <= 20.0 {
        // Good response length (between 0.5x and 20x input length)
        score += 0.3;
    } else if length_ratio > 20.0 {
        // Too verbose
        score += 0.15;
    } else {
        // Too short
        score += 0.1;
    }

    // Ensure score is between 0 and 1
    if score > 1.0 {
        score = 1.0;
    }

    return score;
}

// Hook function called before observation is stored
fn on_before_observation_store(observation) {
    log("Relevance evaluator: Processing observation " + observation.id);

    // Get metadata map
    let metadata = observation.metadata;
    if metadata == () {
        metadata = #{};
    }

    // Get input and output from observation
    let input = "";
    let output = "";

    if has_metadata(observation, "input") {
        input = get_metadata(observation, "input");
    } else if has_metadata(metadata, "input") {
        input = get_metadata(metadata, "input");
    }

    if has_metadata(observation, "output") {
        output = get_metadata(observation, "output");
    } else if has_metadata(metadata, "output") {
        output = get_metadata(metadata, "output");
    }

    if input.len() == 0 || output.len() == 0 {
        log("Relevance evaluator: Missing input or output, skipping");
        return;
    }

    // Calculate relevance score
    let relevance_score = calculate_relevance_score(input, output);

    // Define thresholds
    let pass_threshold = 0.6;
    let warn_threshold = 0.4;

    // Determine if evaluation passed
    let passed = relevance_score >= pass_threshold;
    let warning = relevance_score < warn_threshold;

    // Store evaluation results with namespaced keys
    set_metadata(metadata, "eval.relevance.score", relevance_score);
    set_metadata(metadata, "eval.relevance.passed", passed);
    set_metadata(metadata, "eval.relevance.threshold", pass_threshold);

    // Add details
    let input_keywords = extract_keywords(input);
    let output_keywords = extract_keywords(output);
    let keyword_overlap = calculate_keyword_overlap(input_keywords, output_keywords);

    set_metadata(metadata, "eval.relevance.keyword_overlap", keyword_overlap);
    set_metadata(metadata, "eval.relevance.addresses_input", addresses_input(input, output));
    set_metadata(metadata, "eval.relevance.input_keywords_count", input_keywords.len());
    set_metadata(metadata, "eval.relevance.output_keywords_count", output_keywords.len());

    log("Relevance score: " + relevance_score + " (passed: " + passed + ")");

    // Add warning for low relevance
    if warning {
        warn("Low relevance score: " + relevance_score);
        set_metadata(metadata, "eval.relevance.warning", true);
    }

    // Fail evaluation for very low scores
    if relevance_score < 0.2 {
        set_metadata(metadata, "eval.relevance.failed", true);
        error("Relevance evaluation failed: score " + relevance_score + " below minimum");
    }

    // Update observation metadata
    observation.metadata = metadata;
}
