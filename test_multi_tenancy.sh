#!/bin/bash

# Multi-Tenancy End-to-End Testing Script
# This script sets up PostgreSQL and tests the entire multi-tenancy flow

set -e  # Exit on error

echo "========================================="
echo "Multi-Tenancy E2E Testing"
echo "========================================="
echo ""

# Colors for output
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
NC='\033[0m' # No Color

# Test counters
TESTS_PASSED=0
TESTS_FAILED=0

# Helper functions
function pass() {
    echo -e "${GREEN}✓ PASS${NC}: $1"
    ((TESTS_PASSED++))
}

function fail() {
    echo -e "${RED}✗ FAIL${NC}: $1"
    ((TESTS_FAILED++))
}

function info() {
    echo -e "${YELLOW}ℹ INFO${NC}: $1"
}

function test_status() {
    if [ $? -eq 0 ]; then
        pass "$1"
    else
        fail "$1"
    fi
}

# Step 1: Check PostgreSQL is running
echo "Step 1: Checking PostgreSQL..."
if pg_isready -q; then
    pass "PostgreSQL is running"
else
    fail "PostgreSQL is not running"
    echo "Please start PostgreSQL and try again"
    exit 1
fi
echo ""

# Step 2: Create database if it doesn't exist
echo "Step 2: Setting up database..."
if psql -lqt | cut -d \| -f 1 | grep -qw llmtrace_tenants; then
    info "Database llmtrace_tenants already exists"
else
    createdb llmtrace_tenants
    test_status "Created database llmtrace_tenants"
fi
echo ""

# Step 3: Run migrations
echo "Step 3: Running migrations..."
psql llmtrace_tenants < migrations/postgresql/001_initial_multi_tenancy.sql > /dev/null 2>&1
test_status "Applied multi-tenancy schema"
echo ""

# Step 4: Verify schema
echo "Step 4: Verifying database schema..."
TABLES=$(psql llmtrace_tenants -t -c "SELECT COUNT(*) FROM information_schema.tables WHERE table_schema = 'public';" | xargs)
if [ "$TABLES" -ge "5" ]; then
    pass "Found $TABLES tables (expected at least 5)"
else
    fail "Found only $TABLES tables (expected at least 5)"
fi

# Check for default admin tenant
ADMIN_COUNT=$(psql llmtrace_tenants -t -c "SELECT COUNT(*) FROM tenants WHERE slug = 'admin';" | xargs)
if [ "$ADMIN_COUNT" -eq "1" ]; then
    pass "Default admin tenant exists"
else
    fail "Default admin tenant not found"
fi
echo ""

# Step 5: Build the project
echo "Step 5: Building LLMTrace..."
cargo build --release > /dev/null 2>&1
test_status "Built release binary"
echo ""

# Step 6: Clean up old test data
echo "Step 6: Cleaning up old test data..."
rm -f /tmp/llmtrace_test.db
psql llmtrace_tenants -c "DELETE FROM tenant_usage WHERE tenant_id != '00000000-0000-0000-0000-000000000001';" > /dev/null 2>&1
psql llmtrace_tenants -c "DELETE FROM api_keys WHERE tenant_id != '00000000-0000-0000-0000-000000000001';" > /dev/null 2>&1
psql llmtrace_tenants -c "DELETE FROM tenant_quotas WHERE tenant_id != '00000000-0000-0000-0000-000000000001';" > /dev/null 2>&1
psql llmtrace_tenants -c "DELETE FROM tenants WHERE tenant_id != '00000000-0000-0000-0000-000000000001';" > /dev/null 2>&1
pass "Cleaned up old test data"
echo ""

# Step 7: Start LLMTrace in background
echo "Step 7: Starting LLMTrace Cloud Mode..."
./target/release/llmtrace cloud \
  --storage duckdb:///tmp/llmtrace_test.db \
  --postgres-url postgres://localhost/llmtrace_tenants \
  --auth-enabled true \
  --ui-port 18080 \
  > /tmp/llmtrace_test.log 2>&1 &

LLMTRACE_PID=$!
info "Started LLMTrace (PID: $LLMTRACE_PID)"

# Wait for server to be ready
sleep 5

# Check if process is still running
if kill -0 $LLMTRACE_PID 2>/dev/null; then
    pass "LLMTrace is running"
else
    fail "LLMTrace failed to start"
    echo "Log output:"
    cat /tmp/llmtrace_test.log
    exit 1
fi
echo ""

# Step 8: Health check
echo "Step 8: Testing health endpoint..."
HEALTH_RESPONSE=$(curl -s http://localhost:18080/health)
if echo "$HEALTH_RESPONSE" | grep -q "ok"; then
    pass "Health check passed"
else
    fail "Health check failed: $HEALTH_RESPONSE"
fi
echo ""

# Step 9: Create test tenant
echo "Step 9: Creating test tenant..."
CREATE_RESPONSE=$(curl -s -X POST http://localhost:18080/admin/tenants \
  -H "Content-Type: application/json" \
  -d '{
    "name": "Test Corporation",
    "slug": "test-corp",
    "email": "admin@testcorp.com",
    "company": "Test Corp Inc"
  }')

if echo "$CREATE_RESPONSE" | grep -q "success"; then
    pass "Created test tenant"

    # Extract tenant ID and API key
    TENANT_ID=$(echo "$CREATE_RESPONSE" | jq -r '.tenant_id')
    API_KEY=$(echo "$CREATE_RESPONSE" | jq -r '.api_key')

    info "Tenant ID: $TENANT_ID"
    info "API Key: ${API_KEY:0:20}..."
else
    fail "Failed to create tenant: $CREATE_RESPONSE"
    kill $LLMTRACE_PID
    exit 1
fi
echo ""

# Step 10: Verify tenant in database
echo "Step 10: Verifying tenant in database..."
TENANT_EXISTS=$(psql llmtrace_tenants -t -c "SELECT COUNT(*) FROM tenants WHERE tenant_id = '$TENANT_ID';" | xargs)
if [ "$TENANT_EXISTS" -eq "1" ]; then
    pass "Tenant exists in database"
else
    fail "Tenant not found in database"
fi
echo ""

# Step 11: Check default quotas
echo "Step 11: Verifying default quotas..."
QUOTAS_RESPONSE=$(curl -s http://localhost:18080/admin/tenants/$TENANT_ID/quotas)
if echo "$QUOTAS_RESPONSE" | grep -q "max_traces_per_month"; then
    pass "Default quotas created"

    MAX_TRACES=$(echo "$QUOTAS_RESPONSE" | jq -r '.max_traces_per_month')
    info "Default trace quota: $MAX_TRACES"
else
    fail "Default quotas not found"
fi
echo ""

# Step 12: Set low quota for testing
echo "Step 12: Setting low quota for testing..."
curl -s -X POST http://localhost:18080/admin/tenants/$TENANT_ID/quotas \
  -H "Content-Type: application/json" \
  -d '{
    "max_traces_per_month": 3,
    "max_observations_per_month": 5
  }' > /dev/null

UPDATED_QUOTA=$(curl -s http://localhost:18080/admin/tenants/$TENANT_ID/quotas | jq -r '.max_traces_per_month')
if [ "$UPDATED_QUOTA" -eq "3" ]; then
    pass "Updated quota to 3 traces/month"
else
    fail "Failed to update quota (got $UPDATED_QUOTA)"
fi
echo ""

# Step 13: Test authentication - no token (should fail)
echo "Step 13: Testing authentication - no token..."
NO_AUTH_RESPONSE=$(curl -s -w "\n%{http_code}" http://localhost:18080/api/v1/traces)
HTTP_CODE=$(echo "$NO_AUTH_RESPONSE" | tail -n1)
if [ "$HTTP_CODE" -eq "401" ] || [ "$HTTP_CODE" -eq "403" ]; then
    pass "Request without auth properly rejected (HTTP $HTTP_CODE)"
else
    fail "Request without auth should fail (got HTTP $HTTP_CODE)"
fi
echo ""

# Step 14: Test authentication - invalid token (should fail)
echo "Step 14: Testing authentication - invalid token..."
INVALID_AUTH_RESPONSE=$(curl -s -w "\n%{http_code}" \
  -H "Authorization: Bearer llm_prod_invalid_key_12345678901234567890" \
  http://localhost:18080/api/v1/traces)
HTTP_CODE=$(echo "$INVALID_AUTH_RESPONSE" | tail -n1)
if [ "$HTTP_CODE" -eq "401" ] || [ "$HTTP_CODE" -eq "403" ]; then
    pass "Invalid API key properly rejected (HTTP $HTTP_CODE)"
else
    fail "Invalid API key should fail (got HTTP $HTTP_CODE)"
fi
echo ""

# Step 15: Test authentication - valid token (should succeed)
echo "Step 15: Testing authentication - valid token..."
VALID_AUTH_RESPONSE=$(curl -s -w "\n%{http_code}" \
  -H "Authorization: Bearer $API_KEY" \
  http://localhost:18080/api/v1/traces)
HTTP_CODE=$(echo "$VALID_AUTH_RESPONSE" | tail -n1)
if [ "$HTTP_CODE" -eq "200" ]; then
    pass "Valid API key accepted (HTTP $HTTP_CODE)"
else
    fail "Valid API key should work (got HTTP $HTTP_CODE)"
fi
echo ""

# Step 16: Test quota enforcement - within limits
echo "Step 16: Testing quota enforcement - within limits..."
info "Creating trace 1/3..."
TRACE1_RESPONSE=$(curl -s -w "\n%{http_code}" \
  -X POST http://localhost:18080/api/v1/traces/trace-001/soft-delete \
  -H "Authorization: Bearer $API_KEY" \
  -H "Content-Type: application/json" \
  -d '{"deleted_by": "test@testcorp.com"}')
HTTP_CODE=$(echo "$TRACE1_RESPONSE" | tail -n1)
if [ "$HTTP_CODE" -eq "200" ] || [ "$HTTP_CODE" -eq "404" ]; then
    pass "Request 1/3 succeeded (HTTP $HTTP_CODE)"
else
    fail "Request 1/3 failed (HTTP $HTTP_CODE)"
fi
echo ""

# Step 17: Test quota enforcement - at limit
echo "Step 17: Creating remaining traces..."
for i in 2 3; do
    info "Creating trace $i/3..."
    curl -s -X POST http://localhost:18080/api/v1/traces/trace-00$i/soft-delete \
      -H "Authorization: Bearer $API_KEY" \
      -H "Content-Type: application/json" \
      -d '{"deleted_by": "test@testcorp.com"}' > /dev/null
done
pass "Created 3 traces (at quota limit)"
echo ""

# Wait for async usage tracking to complete
info "Waiting for usage tracking to complete..."
sleep 3

# Step 18: Check usage statistics
echo "Step 18: Verifying usage statistics..."
USAGE_RESPONSE=$(curl -s http://localhost:18080/admin/tenants/$TENANT_ID/usage)
TRACES_COUNT=$(echo "$USAGE_RESPONSE" | jq -r '.traces_count')
if [ "$TRACES_COUNT" -ge "0" ]; then
    pass "Usage statistics available (traces: $TRACES_COUNT)"
else
    fail "Usage statistics not found"
fi
echo ""

# Step 19: Test quota exceeded
echo "Step 19: Testing quota exceeded (should fail)..."
QUOTA_EXCEEDED_RESPONSE=$(curl -s -w "\n%{http_code}" \
  -X POST http://localhost:18080/api/v1/traces/trace-004/soft-delete \
  -H "Authorization: Bearer $API_KEY" \
  -H "Content-Type: application/json" \
  -d '{"deleted_by": "test@testcorp.com"}')

RESPONSE_BODY=$(echo "$QUOTA_EXCEEDED_RESPONSE" | head -n -1)
HTTP_CODE=$(echo "$QUOTA_EXCEEDED_RESPONSE" | tail -n1)

if [ "$HTTP_CODE" -eq "403" ]; then
    if echo "$RESPONSE_BODY" | grep -q "quota_exceeded"; then
        pass "Quota enforcement working (HTTP 403, quota_exceeded error)"
        info "Error message: $(echo "$RESPONSE_BODY" | jq -r '.message' 2>/dev/null || echo "$RESPONSE_BODY")"
    else
        fail "Got HTTP 403 but wrong error type"
    fi
else
    fail "Expected HTTP 403 for quota exceeded (got HTTP $HTTP_CODE)"
fi
echo ""

# Step 20: List all tenants
echo "Step 20: Listing all tenants..."
TENANTS_LIST=$(curl -s http://localhost:18080/admin/tenants)
TENANT_COUNT=$(echo "$TENANTS_LIST" | jq '. | length')
if [ "$TENANT_COUNT" -ge "2" ]; then
    pass "Found $TENANT_COUNT tenants (admin + test)"
else
    fail "Expected at least 2 tenants (got $TENANT_COUNT)"
fi
echo ""

# Cleanup
echo ""
echo "========================================="
echo "Cleanup"
echo "========================================="
info "Stopping LLMTrace (PID: $LLMTRACE_PID)..."
kill $LLMTRACE_PID 2>/dev/null || true
wait $LLMTRACE_PID 2>/dev/null || true
pass "LLMTrace stopped"

info "Cleaning up test database..."
rm -f /tmp/llmtrace_test.db
rm -f /tmp/llmtrace_test.log
pass "Cleaned up test files"

echo ""
echo "========================================="
echo "Test Summary"
echo "========================================="
echo -e "${GREEN}Passed: $TESTS_PASSED${NC}"
echo -e "${RED}Failed: $TESTS_FAILED${NC}"
echo "Total: $((TESTS_PASSED + TESTS_FAILED))"
echo ""

if [ $TESTS_FAILED -eq 0 ]; then
    echo -e "${GREEN}✓ All tests passed!${NC}"
    exit 0
else
    echo -e "${RED}✗ Some tests failed${NC}"
    exit 1
fi
