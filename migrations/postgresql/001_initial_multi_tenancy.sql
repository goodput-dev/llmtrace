-- Migration: 001_initial_multi_tenancy.sql
-- Description: Create multi-tenancy schema for LLMTrace
-- Date: 2025-11-13

-- ============================================================================
-- Tenants Table
-- ============================================================================

CREATE TABLE tenants (
    -- Identity
    tenant_id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    name VARCHAR(255) NOT NULL UNIQUE,
    slug VARCHAR(100) NOT NULL UNIQUE,  -- URL-friendly identifier

    -- Contact
    email VARCHAR(255) NOT NULL,
    company VARCHAR(255),

    -- Authentication
    api_key_hash VARCHAR(255) NOT NULL UNIQUE,  -- bcrypt hash of API key
    api_key_prefix VARCHAR(8) NOT NULL,         -- First 8 chars for display (llm_xxxxx)

    -- Configuration
    storage_backend VARCHAR(50) NOT NULL DEFAULT 'duckdb',  -- 'duckdb', 'clickhouse', 's3'
    storage_config JSONB,  -- Backend-specific configuration

    -- Status
    status VARCHAR(20) NOT NULL DEFAULT 'active',  -- 'active', 'suspended', 'deleted', 'trial'
    trial_ends_at TIMESTAMP,

    -- Timestamps
    created_at TIMESTAMP NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMP NOT NULL DEFAULT NOW(),
    deleted_at TIMESTAMP,

    -- Constraints
    CONSTRAINT valid_status CHECK (status IN ('active', 'suspended', 'deleted', 'trial'))
);

-- Indexes
CREATE INDEX idx_tenants_api_key_hash ON tenants(api_key_hash);
CREATE INDEX idx_tenants_status ON tenants(status);
CREATE INDEX idx_tenants_slug ON tenants(slug);
CREATE INDEX idx_tenants_email ON tenants(email);

-- Comments
COMMENT ON TABLE tenants IS 'Multi-tenant customer accounts';
COMMENT ON COLUMN tenants.api_key_hash IS 'Bcrypt hash of the API key';
COMMENT ON COLUMN tenants.api_key_prefix IS 'First 8 characters of API key for display (e.g., llm_prod)';

-- ============================================================================
-- Tenant Quotas Table
-- ============================================================================

CREATE TABLE tenant_quotas (
    quota_id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id UUID NOT NULL REFERENCES tenants(tenant_id) ON DELETE CASCADE,

    -- Trace Quotas
    max_traces_per_month INTEGER,        -- NULL = unlimited
    max_observations_per_month INTEGER,  -- NULL = unlimited

    -- Storage Quotas
    max_storage_gb DECIMAL(10, 2),       -- NULL = unlimited

    -- API Quotas
    max_api_calls_per_day INTEGER,       -- NULL = unlimited
    max_api_calls_per_month INTEGER,     -- NULL = unlimited

    -- Retention
    max_retention_days INTEGER DEFAULT 90,  -- Maximum allowed retention period

    -- Features
    features JSONB DEFAULT '{}',  -- Feature flags: {"soft_delete": true, "exports": true}

    -- Timestamps
    created_at TIMESTAMP NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMP NOT NULL DEFAULT NOW(),

    -- Constraints
    UNIQUE(tenant_id)
);

-- Indexes
CREATE INDEX idx_tenant_quotas_tenant ON tenant_quotas(tenant_id);

-- Comments
COMMENT ON TABLE tenant_quotas IS 'Per-tenant quota limits';
COMMENT ON COLUMN tenant_quotas.max_traces_per_month IS 'Maximum traces per month (NULL = unlimited)';
COMMENT ON COLUMN tenant_quotas.features IS 'JSON object of enabled features';

-- ============================================================================
-- Tenant Usage Tracking Table
-- ============================================================================

CREATE TABLE tenant_usage (
    usage_id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id UUID NOT NULL REFERENCES tenants(tenant_id) ON DELETE CASCADE,

    -- Time Period
    month VARCHAR(7) NOT NULL,  -- 'YYYY-MM'

    -- Trace Metrics
    traces_count INTEGER DEFAULT 0,
    observations_count INTEGER DEFAULT 0,
    scores_count INTEGER DEFAULT 0,
    sessions_count INTEGER DEFAULT 0,

    -- Storage Metrics
    storage_bytes BIGINT DEFAULT 0,
    storage_gb DECIMAL(10, 2) GENERATED ALWAYS AS (storage_bytes / 1073741824.0) STORED,

    -- API Metrics
    api_calls_count INTEGER DEFAULT 0,

    -- Cost Tracking (for billing)
    total_cost DECIMAL(10, 2) DEFAULT 0.00,

    -- Timestamps
    updated_at TIMESTAMP NOT NULL DEFAULT NOW(),

    -- Constraints
    UNIQUE(tenant_id, month)
);

-- Indexes
CREATE INDEX idx_tenant_usage_tenant_month ON tenant_usage(tenant_id, month);
CREATE INDEX idx_tenant_usage_month ON tenant_usage(month);

-- Comments
COMMENT ON TABLE tenant_usage IS 'Monthly usage statistics per tenant';
COMMENT ON COLUMN tenant_usage.month IS 'Month in YYYY-MM format';
COMMENT ON COLUMN tenant_usage.storage_gb IS 'Auto-calculated from storage_bytes';

-- ============================================================================
-- API Keys Table (for key rotation)
-- ============================================================================

CREATE TABLE api_keys (
    key_id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id UUID NOT NULL REFERENCES tenants(tenant_id) ON DELETE CASCADE,

    -- Key Details
    key_hash VARCHAR(255) NOT NULL UNIQUE,
    key_prefix VARCHAR(8) NOT NULL,  -- First 8 chars for display
    name VARCHAR(100),               -- User-defined name (e.g., "Production", "Staging")

    -- Permissions
    scopes JSONB DEFAULT '["read", "write"]',  -- ["read", "write", "admin"]

    -- Status
    is_active BOOLEAN DEFAULT TRUE,
    expires_at TIMESTAMP,
    last_used_at TIMESTAMP,

    -- Timestamps
    created_at TIMESTAMP NOT NULL DEFAULT NOW(),
    revoked_at TIMESTAMP,

    -- Constraints
    CONSTRAINT valid_scopes CHECK (scopes ?| ARRAY['read', 'write', 'admin'])
);

-- Indexes
CREATE INDEX idx_api_keys_tenant ON api_keys(tenant_id);
CREATE INDEX idx_api_keys_hash ON api_keys(key_hash) WHERE is_active = TRUE;
CREATE INDEX idx_api_keys_active ON api_keys(tenant_id, is_active);

-- Comments
COMMENT ON TABLE api_keys IS 'API keys for authentication (supports key rotation)';
COMMENT ON COLUMN api_keys.scopes IS 'JSON array of permissions: ["read", "write", "admin"]';
COMMENT ON COLUMN api_keys.last_used_at IS 'Last time this key was used (updated on each request)';

-- ============================================================================
-- Audit Log Table
-- ============================================================================

CREATE TABLE audit_log (
    log_id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    tenant_id UUID REFERENCES tenants(tenant_id) ON DELETE SET NULL,

    -- Event Details
    event_type VARCHAR(50) NOT NULL,  -- 'tenant.created', 'trace.deleted', 'quota.exceeded'
    resource_type VARCHAR(50),        -- 'tenant', 'trace', 'api_key'
    resource_id VARCHAR(255),

    -- Actor
    actor_type VARCHAR(50),  -- 'user', 'system', 'api_key'
    actor_id VARCHAR(255),

    -- Details
    metadata JSONB,
    ip_address INET,
    user_agent TEXT,

    -- Timestamp
    created_at TIMESTAMP NOT NULL DEFAULT NOW(),

    -- Constraints
    CHECK (event_type ~ '^[a-z_]+\.[a-z_]+$')
);

-- Indexes
CREATE INDEX idx_audit_log_tenant ON audit_log(tenant_id, created_at DESC);
CREATE INDEX idx_audit_log_event_type ON audit_log(event_type);
CREATE INDEX idx_audit_log_created_at ON audit_log(created_at DESC);
CREATE INDEX idx_audit_log_resource ON audit_log(resource_type, resource_id);

-- Comments
COMMENT ON TABLE audit_log IS 'Audit trail for all tenant and resource operations';
COMMENT ON COLUMN audit_log.event_type IS 'Dot-separated event type (e.g., tenant.created, trace.deleted)';
COMMENT ON COLUMN audit_log.metadata IS 'Additional event-specific data';

-- ============================================================================
-- Triggers
-- ============================================================================

-- Auto-create default quotas for new tenants
CREATE OR REPLACE FUNCTION set_default_quotas()
RETURNS TRIGGER AS $$
BEGIN
    INSERT INTO tenant_quotas (
        tenant_id,
        max_traces_per_month,
        max_observations_per_month,
        max_storage_gb,
        max_api_calls_per_day,
        max_api_calls_per_month,
        max_retention_days,
        features
    )
    VALUES (
        NEW.tenant_id,
        100000,  -- 100K traces/month
        500000,  -- 500K observations/month
        10.0,    -- 10 GB storage
        100000,  -- 100K API calls/day
        1000000, -- 1M API calls/month
        90,      -- 90 days retention
        '{"soft_delete": true, "exports": true, "analytics": true}'::jsonb
    );

    RETURN NEW;
END;
$$ LANGUAGE plpgsql;

CREATE TRIGGER create_default_quotas
    AFTER INSERT ON tenants
    FOR EACH ROW
    EXECUTE FUNCTION set_default_quotas();

-- Update updated_at timestamp
CREATE OR REPLACE FUNCTION update_updated_at()
RETURNS TRIGGER AS $$
BEGIN
    NEW.updated_at = NOW();
    RETURN NEW;
END;
$$ LANGUAGE plpgsql;

CREATE TRIGGER update_tenants_updated_at
    BEFORE UPDATE ON tenants
    FOR EACH ROW
    EXECUTE FUNCTION update_updated_at();

CREATE TRIGGER update_tenant_quotas_updated_at
    BEFORE UPDATE ON tenant_quotas
    FOR EACH ROW
    EXECUTE FUNCTION update_updated_at();

CREATE TRIGGER update_tenant_usage_updated_at
    BEFORE UPDATE ON tenant_usage
    FOR EACH ROW
    EXECUTE FUNCTION update_updated_at();

-- ============================================================================
-- Helper Functions
-- ============================================================================

-- Function to generate API key prefix
CREATE OR REPLACE FUNCTION generate_api_key_prefix(environment TEXT DEFAULT 'prod')
RETURNS VARCHAR(8) AS $$
BEGIN
    RETURN 'llm_' || environment;
END;
$$ LANGUAGE plpgsql;

-- Function to check if tenant has exceeded quota
CREATE OR REPLACE FUNCTION check_quota_exceeded(
    p_tenant_id UUID,
    p_quota_type VARCHAR,
    p_current_value INTEGER
)
RETURNS BOOLEAN AS $$
DECLARE
    v_limit INTEGER;
BEGIN
    SELECT
        CASE p_quota_type
            WHEN 'traces' THEN max_traces_per_month
            WHEN 'observations' THEN max_observations_per_month
            WHEN 'api_calls_day' THEN max_api_calls_per_day
            WHEN 'api_calls_month' THEN max_api_calls_per_month
            ELSE NULL
        END
    INTO v_limit
    FROM tenant_quotas
    WHERE tenant_id = p_tenant_id;

    -- NULL = unlimited
    IF v_limit IS NULL THEN
        RETURN FALSE;
    END IF;

    RETURN p_current_value >= v_limit;
END;
$$ LANGUAGE plpgsql;

-- ============================================================================
-- Sample Data (for development/testing)
-- ============================================================================

-- Insert a default admin tenant
INSERT INTO tenants (
    tenant_id,
    name,
    slug,
    email,
    company,
    api_key_hash,
    api_key_prefix,
    status
) VALUES (
    '00000000-0000-0000-0000-000000000001',
    'Default Admin',
    'admin',
    'admin@llmtrace.com',
    'LLMTrace',
    '$2b$12$LQv3c1yqBWVHxkd0LHAkCOYz6TtxMQJqhN8/LewY5/TKWxE3YMH.e',  -- Hash of 'admin-key-change-in-prod'
    'llm_admi',
    'active'
);

-- Note: Quotas will be auto-created by trigger

-- Insert audit log entry for admin tenant creation
INSERT INTO audit_log (
    tenant_id,
    event_type,
    resource_type,
    resource_id,
    actor_type,
    actor_id,
    metadata
) VALUES (
    '00000000-0000-0000-0000-000000000001',
    'tenant.created',
    'tenant',
    '00000000-0000-0000-0000-000000000001',
    'system',
    'migration',
    '{"source": "001_initial_multi_tenancy.sql", "note": "Default admin tenant"}'::jsonb
);

-- ============================================================================
-- Grants (for application user)
-- ============================================================================

-- Create application user (if doesn't exist)
-- Note: Run this separately with superuser privileges
-- CREATE USER llmtrace_app WITH PASSWORD 'change_me_in_prod';

-- Grant permissions
-- GRANT SELECT, INSERT, UPDATE, DELETE ON ALL TABLES IN SCHEMA public TO llmtrace_app;
-- GRANT USAGE, SELECT ON ALL SEQUENCES IN SCHEMA public TO llmtrace_app;
-- GRANT EXECUTE ON ALL FUNCTIONS IN SCHEMA public TO llmtrace_app;

-- ============================================================================
-- Verification Queries
-- ============================================================================

-- Check if migration was successful
DO $$
DECLARE
    v_tenant_count INTEGER;
    v_quota_count INTEGER;
BEGIN
    SELECT COUNT(*) INTO v_tenant_count FROM tenants;
    SELECT COUNT(*) INTO v_quota_count FROM tenant_quotas;

    IF v_tenant_count = 0 THEN
        RAISE EXCEPTION 'Migration failed: No tenants created';
    END IF;

    IF v_quota_count = 0 THEN
        RAISE EXCEPTION 'Migration failed: No quotas created (trigger may have failed)';
    END IF;

    RAISE NOTICE 'Migration successful: % tenants, % quotas', v_tenant_count, v_quota_count;
END $$;

-- End of migration
