-- Migration: 002_share_links.sql
-- Description: Add shareable trace links functionality
-- Date: 2025-01-10

-- ============================================================================
-- Share Links Table
-- ============================================================================

CREATE TABLE share_links (
    -- Identity
    id TEXT PRIMARY KEY,
    trace_id TEXT NOT NULL,
    tenant_id UUID NOT NULL REFERENCES tenants(tenant_id) ON DELETE CASCADE,

    -- Link Details
    created_by TEXT,  -- User ID or API key prefix who created the link
    title TEXT,       -- Optional title for the shared view

    -- Highlighting
    highlight_span_id TEXT,  -- Optional: highlight specific observation

    -- Expiration and Access Control
    expires_at TIMESTAMP,
    is_active BOOLEAN NOT NULL DEFAULT TRUE,

    -- Analytics
    access_count INTEGER NOT NULL DEFAULT 0,
    last_accessed_at TIMESTAMP,

    -- Timestamps
    created_at TIMESTAMP NOT NULL DEFAULT NOW(),

    -- Indexes for foreign keys (trace_id references trace in tenant-specific storage)
    -- Note: We don't add a FK constraint since traces might be in DuckDB/ClickHouse
    CONSTRAINT share_link_id_format CHECK (id ~ '^[a-zA-Z0-9_-]{8,32}$')
);

-- Indexes
CREATE INDEX idx_share_links_trace ON share_links(trace_id);
CREATE INDEX idx_share_links_tenant ON share_links(tenant_id);
CREATE INDEX idx_share_links_active ON share_links(is_active) WHERE is_active = TRUE;
CREATE INDEX idx_share_links_expires ON share_links(expires_at) WHERE expires_at IS NOT NULL;
CREATE INDEX idx_share_links_created_at ON share_links(created_at DESC);

-- Comments
COMMENT ON TABLE share_links IS 'Shareable public links to traces';
COMMENT ON COLUMN share_links.id IS 'URL-safe unique identifier for the share link';
COMMENT ON COLUMN share_links.highlight_span_id IS 'Optional observation ID to highlight in the shared view';
COMMENT ON COLUMN share_links.access_count IS 'Number of times the shared link has been accessed';

-- ============================================================================
-- Helper Functions
-- ============================================================================

-- Function to generate URL-safe share link ID
CREATE OR REPLACE FUNCTION generate_share_link_id()
RETURNS TEXT AS $$
DECLARE
    chars TEXT := 'abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789';
    result TEXT := '';
    i INTEGER;
BEGIN
    FOR i IN 1..16 LOOP
        result := result || substr(chars, floor(random() * length(chars) + 1)::int, 1);
    END LOOP;
    RETURN result;
END;
$$ LANGUAGE plpgsql;

-- Function to increment access count and update last_accessed_at
CREATE OR REPLACE FUNCTION record_share_link_access(p_link_id TEXT)
RETURNS BOOLEAN AS $$
DECLARE
    v_is_active BOOLEAN;
    v_expires_at TIMESTAMP;
BEGIN
    SELECT is_active, expires_at
    INTO v_is_active, v_expires_at
    FROM share_links
    WHERE id = p_link_id;

    IF NOT FOUND THEN
        RETURN FALSE;
    END IF;

    -- Check if link is active
    IF NOT v_is_active THEN
        RETURN FALSE;
    END IF;

    -- Check if link has expired
    IF v_expires_at IS NOT NULL AND v_expires_at < NOW() THEN
        -- Auto-deactivate expired links
        UPDATE share_links SET is_active = FALSE WHERE id = p_link_id;
        RETURN FALSE;
    END IF;

    -- Record access
    UPDATE share_links
    SET access_count = access_count + 1,
        last_accessed_at = NOW()
    WHERE id = p_link_id;

    RETURN TRUE;
END;
$$ LANGUAGE plpgsql;

-- ============================================================================
-- Audit Log Entries for Share Link Events
-- ============================================================================

-- Add share link event types to audit
-- Note: No need to alter audit_log table, just use appropriate event_type values:
-- - 'share_link.created'
-- - 'share_link.accessed'
-- - 'share_link.revoked'
-- - 'share_link.expired'

-- ============================================================================
-- Cleanup Job (for expired links)
-- ============================================================================

-- Function to clean up expired share links (deactivate them)
CREATE OR REPLACE FUNCTION cleanup_expired_share_links()
RETURNS INTEGER AS $$
DECLARE
    v_count INTEGER;
BEGIN
    UPDATE share_links
    SET is_active = FALSE
    WHERE is_active = TRUE
      AND expires_at IS NOT NULL
      AND expires_at < NOW();

    GET DIAGNOSTICS v_count = ROW_COUNT;
    RETURN v_count;
END;
$$ LANGUAGE plpgsql;

-- ============================================================================
-- Verification
-- ============================================================================

DO $$
BEGIN
    -- Verify table exists
    IF NOT EXISTS (SELECT 1 FROM information_schema.tables WHERE table_name = 'share_links') THEN
        RAISE EXCEPTION 'Migration failed: share_links table not created';
    END IF;

    RAISE NOTICE 'Migration 002_share_links.sql completed successfully';
END $$;

-- End of migration
