// Admin API Module
// Provides endpoints for tenant management, API key generation, and usage statistics

use axum::{
    extract::{Path, State},
    http::StatusCode,
    routing::{delete, get, post},
    Json, Router,
};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use std::sync::Arc;
use uuid::Uuid;

use crate::auth::{create_api_key, hash_api_key, revoke_api_key};

// ============================================================================
// Router
// ============================================================================

/// Create admin API router for tenant management
///
/// All endpoints require admin authentication (should be protected by auth middleware)
pub fn create_admin_router(pg_pool: Arc<PgPool>) -> Router {
    Router::new()
        // Tenant management
        .route("/tenants", post(create_tenant))
        .route("/tenants", get(list_tenants))
        .route("/tenants/:tenant_id", get(get_tenant))
        .route("/tenants/:tenant_id", delete(delete_tenant))
        .route("/tenants/:tenant_id/suspend", post(suspend_tenant))
        .route("/tenants/:tenant_id/activate", post(activate_tenant))
        // API key management
        .route("/tenants/:tenant_id/api-keys", post(generate_api_key))
        .route("/tenants/:tenant_id/api-keys", get(list_api_keys))
        .route("/api-keys/:key_id/revoke", post(revoke_key))
        // Usage statistics
        .route("/tenants/:tenant_id/usage", get(get_tenant_usage))
        .route("/tenants/:tenant_id/quotas", get(get_tenant_quotas))
        .route("/tenants/:tenant_id/quotas", post(update_tenant_quotas))
        .with_state(pg_pool)
}

// ============================================================================
// Request/Response Types
// ============================================================================

#[derive(Debug, Deserialize)]
pub struct CreateTenantRequest {
    pub name: String,
    pub slug: String,
    pub email: String,
    pub company: Option<String>,
    pub storage_backend: Option<String>,
    pub initial_api_key_name: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct CreateTenantResponse {
    pub success: bool,
    pub tenant_id: Uuid,
    pub api_key: String, // IMPORTANT: Only shown once!
    pub message: String,
}

#[derive(Debug, Serialize, sqlx::FromRow)]
pub struct TenantInfo {
    pub tenant_id: Uuid,
    pub name: String,
    pub slug: String,
    pub email: String,
    pub company: Option<String>,
    pub status: String,
    pub storage_backend: String,
    pub created_at: chrono::DateTime<chrono::Utc>,
}

#[derive(Debug, Deserialize)]
pub struct GenerateApiKeyRequest {
    pub name: String,
    pub environment: Option<String>,
    pub scopes: Option<Vec<String>>,
}

#[derive(Debug, Serialize)]
pub struct GenerateApiKeyResponse {
    pub success: bool,
    pub api_key: String, // IMPORTANT: Only shown once!
    pub key_prefix: String,
    pub message: String,
}

#[derive(Debug, Serialize, sqlx::FromRow)]
pub struct ApiKeyInfo {
    pub key_id: Uuid,
    pub key_prefix: String,
    pub name: Option<String>,
    pub scopes: Vec<String>,
    pub is_active: bool,
    pub created_at: chrono::DateTime<chrono::Utc>,
    pub last_used_at: Option<chrono::DateTime<chrono::Utc>>,
}

#[derive(Debug, Serialize, sqlx::FromRow)]
pub struct TenantUsage {
    pub tenant_id: Uuid,
    pub month: String,
    pub traces_count: i32,
    pub observations_count: i32,
    pub storage_gb: f64,
    pub api_calls_count: i32,
}

#[derive(Debug, Serialize, sqlx::FromRow)]
pub struct TenantQuotas {
    pub max_traces_per_month: Option<i32>,
    pub max_observations_per_month: Option<i32>,
    pub max_storage_gb: Option<f64>,
    pub max_api_calls_per_day: Option<i32>,
    pub max_api_calls_per_month: Option<i32>,
    pub max_retention_days: i32,
    pub features: serde_json::Value,
}

#[derive(Debug, Deserialize)]
pub struct UpdateQuotasRequest {
    pub max_traces_per_month: Option<i32>,
    pub max_observations_per_month: Option<i32>,
    pub max_storage_gb: Option<f64>,
    pub max_api_calls_per_day: Option<i32>,
    pub max_api_calls_per_month: Option<i32>,
    pub max_retention_days: Option<i32>,
    pub features: Option<serde_json::Value>,
}

#[derive(Debug, Serialize)]
pub struct ErrorResponse {
    pub error: String,
    pub message: String,
}

// ============================================================================
// Tenant Management Endpoints
// ============================================================================

/// Create a new tenant
async fn create_tenant(
    State(pool): State<Arc<PgPool>>,
    Json(payload): Json<CreateTenantRequest>,
) -> Result<Json<CreateTenantResponse>, (StatusCode, Json<ErrorResponse>)> {
    // Generate API key for the tenant
    let api_key = crate::auth::generate_api_key("prod");
    let api_key_hash = hash_api_key(&api_key);
    let api_key_prefix = crate::auth::get_api_key_prefix(&api_key);

    // Insert tenant
    let tenant_id = Uuid::new_v4();
    let storage_backend = payload
        .storage_backend
        .unwrap_or_else(|| "duckdb".to_string());

    sqlx::query(
        r#"
        INSERT INTO tenants (tenant_id, name, slug, email, company, api_key_hash, api_key_prefix, storage_backend, status)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, 'active')
        "#
    )
    .bind(tenant_id)
    .bind(&payload.name)
    .bind(&payload.slug)
    .bind(&payload.email)
    .bind(&payload.company)
    .bind(&api_key_hash)
    .bind(&api_key_prefix)
    .bind(&storage_backend)
    .execute(&*pool)
    .await
    .map_err(|e| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ErrorResponse {
                error: "database_error".to_string(),
                message: format!("Failed to create tenant: {}", e),
            }),
        )
    })?;

    // Default quotas will be created by trigger

    Ok(Json(CreateTenantResponse {
        success: true,
        tenant_id,
        api_key,
        message:
            "Tenant created successfully. IMPORTANT: Save the API key - it won't be shown again!"
                .to_string(),
    }))
}

/// List all tenants
async fn list_tenants(
    State(pool): State<Arc<PgPool>>,
) -> Result<Json<Vec<TenantInfo>>, (StatusCode, Json<ErrorResponse>)> {
    let tenants = sqlx::query_as::<_, TenantInfo>(
        r#"
        SELECT tenant_id, name, slug, email, company, status, storage_backend, created_at
        FROM tenants
        WHERE deleted_at IS NULL
        ORDER BY created_at DESC
        "#,
    )
    .fetch_all(&*pool)
    .await
    .map_err(|e| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ErrorResponse {
                error: "database_error".to_string(),
                message: format!("Failed to list tenants: {}", e),
            }),
        )
    })?;

    Ok(Json(tenants))
}

/// Get tenant by ID
async fn get_tenant(
    Path(tenant_id): Path<Uuid>,
    State(pool): State<Arc<PgPool>>,
) -> Result<Json<TenantInfo>, (StatusCode, Json<ErrorResponse>)> {
    let tenant = sqlx::query_as::<_, TenantInfo>(
        r#"
        SELECT tenant_id, name, slug, email, company, status, storage_backend, created_at
        FROM tenants
        WHERE tenant_id = $1 AND deleted_at IS NULL
        "#,
    )
    .bind(tenant_id)
    .fetch_optional(&*pool)
    .await
    .map_err(|e| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ErrorResponse {
                error: "database_error".to_string(),
                message: format!("Failed to get tenant: {}", e),
            }),
        )
    })?
    .ok_or_else(|| {
        (
            StatusCode::NOT_FOUND,
            Json(ErrorResponse {
                error: "not_found".to_string(),
                message: "Tenant not found".to_string(),
            }),
        )
    })?;

    Ok(Json(tenant))
}

/// Delete tenant (soft delete)
async fn delete_tenant(
    Path(tenant_id): Path<Uuid>,
    State(pool): State<Arc<PgPool>>,
) -> Result<StatusCode, (StatusCode, Json<ErrorResponse>)> {
    let result = sqlx::query(
        r#"
        UPDATE tenants
        SET status = 'deleted', deleted_at = NOW()
        WHERE tenant_id = $1 AND deleted_at IS NULL
        "#,
    )
    .bind(tenant_id)
    .execute(&*pool)
    .await
    .map_err(|e| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ErrorResponse {
                error: "database_error".to_string(),
                message: format!("Failed to delete tenant: {}", e),
            }),
        )
    })?;

    if result.rows_affected() == 0 {
        return Err((
            StatusCode::NOT_FOUND,
            Json(ErrorResponse {
                error: "not_found".to_string(),
                message: "Tenant not found".to_string(),
            }),
        ));
    }

    Ok(StatusCode::NO_CONTENT)
}

/// Suspend tenant
async fn suspend_tenant(
    Path(tenant_id): Path<Uuid>,
    State(pool): State<Arc<PgPool>>,
) -> Result<StatusCode, (StatusCode, Json<ErrorResponse>)> {
    let result = sqlx::query("UPDATE tenants SET status = 'suspended' WHERE tenant_id = $1")
        .bind(tenant_id)
        .execute(&*pool)
        .await
        .map_err(|e| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(ErrorResponse {
                    error: "database_error".to_string(),
                    message: format!("Failed to suspend tenant: {}", e),
                }),
            )
        })?;

    if result.rows_affected() == 0 {
        return Err((
            StatusCode::NOT_FOUND,
            Json(ErrorResponse {
                error: "not_found".to_string(),
                message: "Tenant not found".to_string(),
            }),
        ));
    }

    Ok(StatusCode::NO_CONTENT)
}

/// Activate tenant
async fn activate_tenant(
    Path(tenant_id): Path<Uuid>,
    State(pool): State<Arc<PgPool>>,
) -> Result<StatusCode, (StatusCode, Json<ErrorResponse>)> {
    let result = sqlx::query("UPDATE tenants SET status = 'active' WHERE tenant_id = $1")
        .bind(tenant_id)
        .execute(&*pool)
        .await
        .map_err(|e| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(ErrorResponse {
                    error: "database_error".to_string(),
                    message: format!("Failed to activate tenant: {}", e),
                }),
            )
        })?;

    if result.rows_affected() == 0 {
        return Err((
            StatusCode::NOT_FOUND,
            Json(ErrorResponse {
                error: "not_found".to_string(),
                message: "Tenant not found".to_string(),
            }),
        ));
    }

    Ok(StatusCode::NO_CONTENT)
}

// ============================================================================
// API Key Management Endpoints
// ============================================================================

/// Generate a new API key for a tenant
async fn generate_api_key(
    Path(tenant_id): Path<Uuid>,
    State(pool): State<Arc<PgPool>>,
    Json(payload): Json<GenerateApiKeyRequest>,
) -> Result<Json<GenerateApiKeyResponse>, (StatusCode, Json<ErrorResponse>)> {
    let environment = payload.environment.unwrap_or_else(|| "prod".to_string());
    let scopes = payload
        .scopes
        .unwrap_or_else(|| vec!["read".to_string(), "write".to_string()]);

    let api_key = create_api_key(&pool, tenant_id, &payload.name, &environment, scopes)
        .await
        .map_err(|e| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(ErrorResponse {
                    error: "database_error".to_string(),
                    message: format!("Failed to generate API key: {}", e),
                }),
            )
        })?;

    let key_prefix = crate::auth::get_api_key_prefix(&api_key);

    Ok(Json(GenerateApiKeyResponse {
        success: true,
        api_key,
        key_prefix,
        message:
            "API key generated successfully. IMPORTANT: Save this key - it won't be shown again!"
                .to_string(),
    }))
}

/// List API keys for a tenant
async fn list_api_keys(
    Path(tenant_id): Path<Uuid>,
    State(pool): State<Arc<PgPool>>,
) -> Result<Json<Vec<ApiKeyInfo>>, (StatusCode, Json<ErrorResponse>)> {
    let keys = sqlx::query_as::<_, ApiKeyInfo>(
        r#"
        SELECT key_id, key_prefix, name, scopes, is_active, created_at, last_used_at
        FROM api_keys
        WHERE tenant_id = $1
        ORDER BY created_at DESC
        "#,
    )
    .bind(tenant_id)
    .fetch_all(&*pool)
    .await
    .map_err(|e| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ErrorResponse {
                error: "database_error".to_string(),
                message: format!("Failed to list API keys: {}", e),
            }),
        )
    })?;

    Ok(Json(keys))
}

/// Revoke an API key
async fn revoke_key(
    Path(key_id): Path<Uuid>,
    State(pool): State<Arc<PgPool>>,
) -> Result<StatusCode, (StatusCode, Json<ErrorResponse>)> {
    revoke_api_key(&pool, key_id).await.map_err(|e| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ErrorResponse {
                error: "database_error".to_string(),
                message: format!("Failed to revoke API key: {}", e),
            }),
        )
    })?;

    Ok(StatusCode::NO_CONTENT)
}

// ============================================================================
// Usage Statistics Endpoints
// ============================================================================

/// Get tenant usage for the current month
async fn get_tenant_usage(
    Path(tenant_id): Path<Uuid>,
    State(pool): State<Arc<PgPool>>,
) -> Result<Json<TenantUsage>, (StatusCode, Json<ErrorResponse>)> {
    let current_month = chrono::Utc::now().format("%Y-%m").to_string();

    let usage = sqlx::query_as::<_, TenantUsage>(
        r#"
        SELECT tenant_id, month, traces_count, observations_count, storage_gb, api_calls_count
        FROM tenant_usage
        WHERE tenant_id = $1 AND month = $2
        "#,
    )
    .bind(tenant_id)
    .bind(&current_month)
    .fetch_optional(&*pool)
    .await
    .map_err(|e| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ErrorResponse {
                error: "database_error".to_string(),
                message: format!("Failed to get usage: {}", e),
            }),
        )
    })?
    .unwrap_or(TenantUsage {
        tenant_id,
        month: current_month,
        traces_count: 0,
        observations_count: 0,
        storage_gb: 0.0,
        api_calls_count: 0,
    });

    Ok(Json(usage))
}

/// Get tenant quotas
async fn get_tenant_quotas(
    Path(tenant_id): Path<Uuid>,
    State(pool): State<Arc<PgPool>>,
) -> Result<Json<TenantQuotas>, (StatusCode, Json<ErrorResponse>)> {
    let quotas = sqlx::query_as::<_, TenantQuotas>(
        r#"
        SELECT max_traces_per_month, max_observations_per_month, max_storage_gb,
               max_api_calls_per_day, max_api_calls_per_month, max_retention_days, features
        FROM tenant_quotas
        WHERE tenant_id = $1
        "#,
    )
    .bind(tenant_id)
    .fetch_optional(&*pool)
    .await
    .map_err(|e| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ErrorResponse {
                error: "database_error".to_string(),
                message: format!("Failed to get quotas: {}", e),
            }),
        )
    })?
    .ok_or_else(|| {
        (
            StatusCode::NOT_FOUND,
            Json(ErrorResponse {
                error: "not_found".to_string(),
                message: "Quotas not found for tenant".to_string(),
            }),
        )
    })?;

    Ok(Json(quotas))
}

/// Update tenant quotas
async fn update_tenant_quotas(
    Path(tenant_id): Path<Uuid>,
    State(pool): State<Arc<PgPool>>,
    Json(payload): Json<UpdateQuotasRequest>,
) -> Result<StatusCode, (StatusCode, Json<ErrorResponse>)> {
    let mut query = String::from("UPDATE tenant_quotas SET ");
    let mut updates = Vec::new();
    let mut bind_index = 2; // Start at 2 because $1 is tenant_id

    if payload.max_traces_per_month.is_some() {
        updates.push(format!("max_traces_per_month = ${}", bind_index));
        bind_index += 1;
    }
    if payload.max_observations_per_month.is_some() {
        updates.push(format!("max_observations_per_month = ${}", bind_index));
        bind_index += 1;
    }
    if payload.max_storage_gb.is_some() {
        updates.push(format!("max_storage_gb = ${}", bind_index));
        bind_index += 1;
    }
    if payload.max_api_calls_per_day.is_some() {
        updates.push(format!("max_api_calls_per_day = ${}", bind_index));
        bind_index += 1;
    }
    if payload.max_api_calls_per_month.is_some() {
        updates.push(format!("max_api_calls_per_month = ${}", bind_index));
        bind_index += 1;
    }
    if payload.max_retention_days.is_some() {
        updates.push(format!("max_retention_days = ${}", bind_index));
        bind_index += 1;
    }
    if payload.features.is_some() {
        updates.push(format!("features = ${}", bind_index));
    }

    if updates.is_empty() {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(ErrorResponse {
                error: "invalid_request".to_string(),
                message: "No quota fields to update".to_string(),
            }),
        ));
    }

    query.push_str(&updates.join(", "));
    query.push_str(" WHERE tenant_id = $1");

    let mut query_builder = sqlx::query(&query).bind(tenant_id);

    if let Some(v) = payload.max_traces_per_month {
        query_builder = query_builder.bind(v);
    }
    if let Some(v) = payload.max_observations_per_month {
        query_builder = query_builder.bind(v);
    }
    if let Some(v) = payload.max_storage_gb {
        query_builder = query_builder.bind(v);
    }
    if let Some(v) = payload.max_api_calls_per_day {
        query_builder = query_builder.bind(v);
    }
    if let Some(v) = payload.max_api_calls_per_month {
        query_builder = query_builder.bind(v);
    }
    if let Some(v) = payload.max_retention_days {
        query_builder = query_builder.bind(v);
    }
    if let Some(v) = payload.features {
        query_builder = query_builder.bind(sqlx::types::Json(v));
    }

    query_builder.execute(&*pool).await.map_err(|e| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ErrorResponse {
                error: "database_error".to_string(),
                message: format!("Failed to update quotas: {}", e),
            }),
        )
    })?;

    Ok(StatusCode::NO_CONTENT)
}
