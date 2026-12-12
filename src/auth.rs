// Authentication & Authorization Module
// Provides middleware for API key validation and tenant context injection

use axum::{
    extract::{Request, State},
    http::{HeaderMap, StatusCode},
    middleware::Next,
    response::Response,
    Json,
};
use serde::Serialize;
use sqlx::PgPool;
use std::sync::Arc;
use uuid::Uuid;

// ============================================================================
// Types
// ============================================================================

/// Tenant context injected into request extensions after authentication
#[derive(Debug, Clone)]
pub struct TenantContext {
    pub tenant_id: Uuid,
    pub tenant_name: String,
    pub api_key_id: Uuid,
    pub scopes: Vec<String>,
}

/// Tenant row from database query (includes key_hash for bcrypt verification)
#[derive(Debug, sqlx::FromRow)]
struct TenantRow {
    tenant_id: Uuid,
    name: String,
    key_id: Uuid,
    key_hash: String, // For bcrypt verification
    scopes: sqlx::types::Json<Vec<String>>,
}

/// Error response for authentication failures
#[derive(Debug, Serialize)]
pub struct AuthError {
    pub error: String,
    pub message: String,
}

// ============================================================================
// API Key Hashing
// ============================================================================

/// Hash an API key using bcrypt
///
/// # Arguments
/// * `api_key` - The plaintext API key (e.g., "llm_prod_abc123...")
///
/// # Returns
/// * Bcrypt hash string suitable for database storage
pub fn hash_api_key(api_key: &str) -> String {
    // Use cost factor 12 for production (balance between security and performance)
    bcrypt::hash(api_key, 12).expect("Failed to hash API key")
}

/// Verify an API key against its hash
///
/// # Arguments
/// * `api_key` - The plaintext API key to verify
/// * `hash` - The bcrypt hash from database
///
/// # Returns
/// * `true` if the key matches, `false` otherwise
pub fn verify_api_key(api_key: &str, hash: &str) -> bool {
    bcrypt::verify(api_key, hash).unwrap_or(false)
}

/// Generate a random API key with the standard format
///
/// Format: `llm_<environment>_<32_random_chars>`
///
/// # Arguments
/// * `environment` - Environment name (e.g., "prod", "test", "dev")
///
/// # Returns
/// * New API key string
pub fn generate_api_key(environment: &str) -> String {
    use rand::Rng;
    const CHARSET: &[u8] = b"abcdefghijklmnopqrstuvwxyz0123456789";
    let mut rng = rand::thread_rng();

    let random_part: String = (0..32)
        .map(|_| {
            let idx = rng.gen_range(0..CHARSET.len());
            CHARSET[idx] as char
        })
        .collect();

    format!("llm_{}_{}", environment, random_part)
}

/// Extract the prefix from an API key (first 16 characters)
///
/// We use 16 characters to include environment + some random chars for uniqueness.
/// This reduces collision likelihood while enabling efficient DB lookup.
/// Format: "llm_<env>_" (9 chars) + 7 random chars = good uniqueness
///
/// # Arguments
/// * `api_key` - The full API key
///
/// # Returns
/// * The first 16 characters (e.g., "llm_prod_abc123d")
pub fn get_api_key_prefix(api_key: &str) -> String {
    api_key.chars().take(16).collect()
}

// ============================================================================
// Authentication Middleware
// ============================================================================

/// Authentication middleware that validates API keys and injects tenant context
///
/// # How it works:
/// 1. Extracts API key from Authorization header (Bearer token)
/// 2. Validates format (must start with "llm_" and be at least 40 chars)
/// 3. Hashes the key and looks up tenant in PostgreSQL
/// 4. Verifies tenant is active and key is not expired
/// 5. Injects TenantContext into request extensions
/// 6. Continues to next handler
///
/// # Usage:
/// ```ignore
/// let app = Router::new()
///     .route("/traces", get(get_traces))
///     .layer(middleware::from_fn_with_state(pool.clone(), authenticate))
///     .with_state(pool);
/// ```
pub async fn authenticate(
    State(pool): State<Arc<PgPool>>,
    headers: HeaderMap,
    mut request: Request,
    next: Next,
) -> Result<Response, (StatusCode, Json<AuthError>)> {
    // Extract API key from Authorization header
    let api_key = headers
        .get("Authorization")
        .and_then(|h| h.to_str().ok())
        .and_then(|h| h.strip_prefix("Bearer "))
        .ok_or_else(|| {
            (
                StatusCode::UNAUTHORIZED,
                Json(AuthError {
                    error: "missing_authorization".to_string(),
                    message: "Authorization header with Bearer token is required".to_string(),
                }),
            )
        })?;

    // Validate API key format
    if !api_key.starts_with("llm_") || api_key.len() < 40 {
        return Err((
            StatusCode::UNAUTHORIZED,
            Json(AuthError {
                error: "invalid_api_key_format".to_string(),
                message: "API key must start with 'llm_' and be at least 40 characters".to_string(),
            }),
        ));
    }

    // Extract prefix for efficient database lookup
    // bcrypt produces different hashes each time (random salt), so we can't lookup by hash directly.
    // Instead: lookup by prefix, then verify with bcrypt::verify()
    let key_prefix = get_api_key_prefix(api_key);

    // Query all candidate keys matching the prefix
    // We'll verify each with bcrypt to find the actual match
    let candidates = sqlx::query_as::<_, TenantRow>(
        r#"
        SELECT
            t.tenant_id,
            t.name,
            ak.key_id,
            ak.key_hash,
            ak.scopes
        FROM tenants t
        JOIN api_keys ak ON ak.tenant_id = t.tenant_id
        WHERE ak.key_prefix = $1
          AND ak.is_active = TRUE
          AND (ak.expires_at IS NULL OR ak.expires_at > NOW())
          AND t.status = 'active'
        "#,
    )
    .bind(&key_prefix)
    .fetch_all(&*pool)
    .await
    .map_err(|e| {
        eprintln!("Database error during authentication: {}", e);
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(AuthError {
                error: "database_error".to_string(),
                message: "Failed to authenticate request".to_string(),
            }),
        )
    })?;

    // Verify each candidate with bcrypt to find the actual match
    // Process all candidates to maintain constant-time behavior (prevent timing attacks)
    let mut matched_row: Option<TenantRow> = None;
    for candidate in candidates {
        if verify_api_key(api_key, &candidate.key_hash) {
            matched_row = Some(candidate);
            // Don't break early - process all to prevent timing attacks
        }
    }

    let tenant_row = matched_row.ok_or_else(|| {
        (
            StatusCode::UNAUTHORIZED,
            Json(AuthError {
                error: "invalid_api_key".to_string(),
                message: "Invalid or expired API key".to_string(),
            }),
        )
    })?;

    // Update last_used_at timestamp (fire and forget, don't wait)
    let pool_clone = pool.clone();
    let key_id = tenant_row.key_id;
    tokio::spawn(async move {
        if let Err(e) = sqlx::query("UPDATE api_keys SET last_used_at = NOW() WHERE key_id = $1")
            .bind(key_id)
            .execute(&*pool_clone)
            .await
        {
            tracing::warn!("Failed to update API key last_used_at: {}", e);
        }
    });

    // Create tenant context
    let context = TenantContext {
        tenant_id: tenant_row.tenant_id,
        tenant_name: tenant_row.name,
        api_key_id: tenant_row.key_id,
        scopes: tenant_row.scopes.0,
    };

    // Inject context into request extensions
    request.extensions_mut().insert(Arc::new(context));

    // Continue to next handler
    Ok(next.run(request).await)
}

// ============================================================================
// Authorization Helpers
// ============================================================================

/// Check if the current tenant has a specific scope/permission
///
/// # Arguments
/// * `context` - The tenant context from request extensions
/// * `required_scope` - The scope to check (e.g., "read", "write", "admin")
///
/// # Returns
/// * `true` if tenant has the scope, `false` otherwise
pub fn has_scope(context: &TenantContext, required_scope: &str) -> bool {
    context.scopes.contains(&required_scope.to_string())
}

/// Require a specific scope, returning an error if not present
///
/// # Usage:
/// ```ignore
/// async fn admin_endpoint(
///     Extension(tenant): Extension<Arc<TenantContext>>,
/// ) -> Result<impl IntoResponse, (StatusCode, Json<AuthError>)> {
///     require_scope(&tenant, "admin")?;
///     // ... admin logic
/// }
/// ```
pub fn require_scope(
    context: &TenantContext,
    required_scope: &str,
) -> Result<(), (StatusCode, Json<AuthError>)> {
    if !has_scope(context, required_scope) {
        return Err((
            StatusCode::FORBIDDEN,
            Json(AuthError {
                error: "insufficient_permissions".to_string(),
                message: format!("This operation requires '{}' permission", required_scope),
            }),
        ));
    }
    Ok(())
}

// ============================================================================
// Admin Key Generation
// ============================================================================

/// Generate a new API key for a tenant and store it in the database
///
/// # Arguments
/// * `pool` - PostgreSQL connection pool
/// * `tenant_id` - The tenant UUID
/// * `name` - Human-readable name for the key (e.g., "Production", "Staging")
/// * `environment` - Environment name for key prefix (e.g., "prod", "test")
/// * `scopes` - List of scopes/permissions (e.g., ["read", "write"])
///
/// # Returns
/// * The generated API key (MUST be shown to user once, not stored!)
pub async fn create_api_key(
    pool: &PgPool,
    tenant_id: Uuid,
    name: &str,
    environment: &str,
    scopes: Vec<String>,
) -> Result<String, sqlx::Error> {
    // Generate new API key
    let api_key = generate_api_key(environment);
    let key_hash = hash_api_key(&api_key);
    let key_prefix = get_api_key_prefix(&api_key);

    // Store in database
    sqlx::query(
        r#"
        INSERT INTO api_keys (tenant_id, key_hash, key_prefix, name, scopes, is_active)
        VALUES ($1, $2, $3, $4, $5, TRUE)
        "#,
    )
    .bind(tenant_id)
    .bind(&key_hash)
    .bind(&key_prefix)
    .bind(name)
    .bind(sqlx::types::Json(&scopes))
    .execute(pool)
    .await?;

    Ok(api_key)
}

/// Revoke an API key (soft delete by setting is_active = false)
///
/// # Arguments
/// * `pool` - PostgreSQL connection pool
/// * `key_id` - The API key UUID to revoke
pub async fn revoke_api_key(pool: &PgPool, key_id: Uuid) -> Result<(), sqlx::Error> {
    sqlx::query(
        r#"
        UPDATE api_keys
        SET is_active = FALSE, revoked_at = NOW()
        WHERE key_id = $1
        "#,
    )
    .bind(key_id)
    .execute(pool)
    .await?;

    Ok(())
}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_api_key_generation() {
        let key = generate_api_key("prod");
        assert!(key.starts_with("llm_prod_"));
        assert_eq!(key.len(), 41); // "llm_prod_" (9) + 32 random chars
    }

    #[test]
    fn test_api_key_prefix() {
        let key = "llm_prod_abc123def456ghi789";
        let prefix = get_api_key_prefix(key);
        assert_eq!(prefix, "llm_prod_abc123d"); // First 16 chars
    }

    #[test]
    fn test_hash_and_verify() {
        let key = "llm_test_abc123def456";
        let hash = hash_api_key(key);

        assert!(verify_api_key(key, &hash));
        assert!(!verify_api_key("wrong_key", &hash));
    }

    #[test]
    fn test_tenant_context_scopes() {
        let context = TenantContext {
            tenant_id: Uuid::new_v4(),
            tenant_name: "Test Tenant".to_string(),
            api_key_id: Uuid::new_v4(),
            scopes: vec!["read".to_string(), "write".to_string()],
        };

        assert!(has_scope(&context, "read"));
        assert!(has_scope(&context, "write"));
        assert!(!has_scope(&context, "admin"));
    }
}
