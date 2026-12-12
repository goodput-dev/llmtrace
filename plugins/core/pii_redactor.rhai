// PII Redactor Plugin
// Redacts personally identifiable information from trace data

// Redact email addresses
fn redact_emails(text) {
    if text == () {
        return text;
    }

    // Simple email regex pattern
    // In production, use a more sophisticated approach
    let email_pattern = /[a-zA-Z0-9._%+-]+@[a-zA-Z0-9.-]+\.[a-zA-Z]{2,}/;
    text.replace(email_pattern, "[EMAIL_REDACTED]")
}

// Redact phone numbers
fn redact_phones(text) {
    if text == () {
        return text;
    }

    // Simple phone number patterns
    // US format: (123) 456-7890 or 123-456-7890
    let phone_pattern = /\d{3}[-.]?\d{3}[-.]?\d{4}/;
    text.replace(phone_pattern, "[PHONE_REDACTED]")
}

// Redact SSN
fn redact_ssn(text) {
    if text == () {
        return text;
    }

    // SSN format: 123-45-6789
    let ssn_pattern = /\d{3}-\d{2}-\d{4}/;
    text.replace(ssn_pattern, "[SSN_REDACTED]")
}

// Main hook: called when a trace is received
fn on_trace_received(trace, ctx) {
    log_info(`[PII Redactor] Processing trace ${trace.id}`);

    // Redact PII from input
    if trace.input != () {
        if type_of(trace.input) == "string" {
            trace.input = redact_emails(trace.input);
            trace.input = redact_phones(trace.input);
            trace.input = redact_ssn(trace.input);
        }
    }

    // Redact PII from output
    if trace.output != () {
        if type_of(trace.output) == "string" {
            trace.output = redact_emails(trace.output);
            trace.output = redact_phones(trace.output);
            trace.output = redact_ssn(trace.output);
        }
    }

    trace
}

// Hook: called when an observation is received
fn on_observation_received(obs, ctx) {
    log_debug(`[PII Redactor] Processing observation ${obs.id}`);

    // Redact PII from input
    if obs.input != () {
        if type_of(obs.input) == "string" {
            obs.input = redact_emails(obs.input);
            obs.input = redact_phones(obs.input);
            obs.input = redact_ssn(obs.input);
        }
    }

    // Redact PII from output
    if obs.output != () {
        if type_of(obs.output) == "string" {
            obs.output = redact_emails(obs.output);
            obs.output = redact_phones(obs.output);
            obs.output = redact_ssn(obs.output);
        }
    }

    obs
}
