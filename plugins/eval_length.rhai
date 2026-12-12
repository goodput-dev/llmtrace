// Length Evaluator Plugin
// Evaluates whether LLM response length is appropriate for the given input

// Plugin configuration
fn config() {
    #{
        name: "eval_length",
        description: "Evaluates appropriateness of response length",
        version: "1.0.0",
        hooks: ["before_observation_store"],
        component: "llm",
        enabled: true,
        category: "evaluation"
    }
}

// Helper function to count words
fn count_words(text) {
    if text.len() == 0 {
        return 0;
    }

    let words = text.split(" ");
    let count = 0;

    for word in words {
        let trimmed = word.trim();
        if trimmed.len() > 0 {
            count += 1;
        }
    }

    return count;
}

// Helper function to count sentences
fn count_sentences(text) {
    let sentence_endings = [". ", "! ", "? ", ".\n", "!\n", "?\n"];
    let count = 0;

    for ending in sentence_endings {
        let pos = 0;
        loop {
            pos = text.index_of(ending, pos);
            if pos == () {
                break;
            }
            count += 1;
            pos += ending.len();
        }
    }

    // Add 1 if text doesn't end with punctuation but has content
    if count == 0 && text.len() > 0 {
        count = 1;
    }

    return count;
}

// Determine expected response length category based on input
fn classify_input_type(input) {
    let lower_input = input.to_lower();

    // Simple question types that need short answers
    if lower_input.contains("yes or no") || lower_input.contains("true or false") {
        return "very_short";  // 1-20 words
    }

    // Factual questions
    if lower_input.starts_with("what is") ||
       lower_input.starts_with("who is") ||
       lower_input.starts_with("when") {
        return "short";  // 20-50 words
    }

    // Explanation requests
    if lower_input.contains("explain") ||
       lower_input.contains("describe") ||
       lower_input.contains("how does") {
        return "medium";  // 50-200 words
    }

    // Analysis or detailed requests
    if lower_input.contains("analyze") ||
       lower_input.contains("compare") ||
       lower_input.contains("discuss") ||
       lower_input.contains("elaborate") {
        return "long";  // 200-500 words
    }

    // Essay or comprehensive requests
    if lower_input.contains("write an essay") ||
       lower_input.contains("comprehensive") ||
       lower_input.contains("detailed analysis") {
        return "very_long";  // 500+ words
    }

    // Default to medium for general queries
    return "medium";
}

// Get expected word count range for input type
fn get_expected_range(input_type) {
    if input_type == "very_short" {
        return [1, 20];
    } else if input_type == "short" {
        return [20, 50];
    } else if input_type == "medium" {
        return [50, 200];
    } else if input_type == "long" {
        return [200, 500];
    } else if input_type == "very_long" {
        return [500, 2000];
    }

    // Default medium range
    return [50, 200];
}

// Calculate length appropriateness score
fn calculate_length_score(input, output) {
    if output.len() == 0 {
        return 0.0;
    }

    let output_words = count_words(output);

    // Classify expected length based on input
    let input_type = classify_input_type(input);
    let expected_range = get_expected_range(input_type);
    let min_words = expected_range[0];
    let max_words = expected_range[1];

    let score = 1.0;

    // Check if within expected range
    if output_words >= min_words && output_words <= max_words {
        // Perfect - within range
        return 1.0;
    } else if output_words < min_words {
        // Too short
        let shortness_ratio = output_words.to_float() / min_words.to_float();

        if shortness_ratio < 0.3 {
            // Extremely short
            score = 0.3;
        } else if shortness_ratio < 0.5 {
            // Very short
            score = 0.5;
        } else {
            // Slightly short
            score = 0.7;
        }
    } else {
        // Too long
        let excess_ratio = output_words.to_float() / max_words.to_float();

        if excess_ratio > 3.0 {
            // Extremely verbose
            score = 0.3;
        } else if excess_ratio > 2.0 {
            // Very verbose
            score = 0.5;
        } else {
            // Slightly verbose
            score = 0.75;
        }
    }

    return score;
}

// Hook function called before observation is stored
fn on_before_observation_store(observation) {
    log("Length evaluator: Processing observation " + observation.id);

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

    if output.len() == 0 {
        log("Length evaluator: No output found, skipping");
        return;
    }

    // Count metrics
    let char_count = output.len();
    let word_count = count_words(output);
    let sentence_count = count_sentences(output);

    // Calculate length appropriateness score
    let length_score = 1.0;

    if input.len() > 0 {
        length_score = calculate_length_score(input, output);
    }

    // Define thresholds
    let pass_threshold = 0.6;
    let warn_threshold = 0.4;

    // Determine if evaluation passed
    let passed = length_score >= pass_threshold;
    let warning = length_score < warn_threshold;

    // Classify input type and get expected range
    let input_type = "unknown";
    let expected_min = 0;
    let expected_max = 0;

    if input.len() > 0 {
        input_type = classify_input_type(input);
        let range = get_expected_range(input_type);
        expected_min = range[0];
        expected_max = range[1];
    }

    // Store evaluation results with namespaced keys
    set_metadata(metadata, "eval.length.score", length_score);
    set_metadata(metadata, "eval.length.passed", passed);
    set_metadata(metadata, "eval.length.threshold", pass_threshold);

    // Store metrics
    set_metadata(metadata, "eval.length.char_count", char_count);
    set_metadata(metadata, "eval.length.word_count", word_count);
    set_metadata(metadata, "eval.length.sentence_count", sentence_count);

    // Store expected range
    set_metadata(metadata, "eval.length.input_type", input_type);
    set_metadata(metadata, "eval.length.expected_min_words", expected_min);
    set_metadata(metadata, "eval.length.expected_max_words", expected_max);

    // Determine length classification
    let classification = "appropriate";

    if word_count < expected_min {
        if word_count < expected_min * 0.5 {
            classification = "too_short";
        } else {
            classification = "slightly_short";
        }
    } else if word_count > expected_max {
        if word_count > expected_max * 2.0 {
            classification = "too_long";
        } else {
            classification = "slightly_long";
        }
    }

    set_metadata(metadata, "eval.length.classification", classification);

    log("Length score: " + length_score + " (" + word_count + " words, " + classification + ")");

    // Add warning for inappropriate length
    if warning {
        warn("Inappropriate response length: " + word_count + " words (expected " + expected_min + "-" + expected_max + ")");
        set_metadata(metadata, "eval.length.warning", true);
    }

    // Fail evaluation for very inappropriate lengths
    if length_score < 0.3 {
        set_metadata(metadata, "eval.length.failed", true);
        error("Length evaluation failed: score " + length_score);
    }

    // Update observation metadata
    observation.metadata = metadata;
}
