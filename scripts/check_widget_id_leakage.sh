#!/bin/bash
# SPEC-HAL-087 Stage 4: Check for WidgetInternalId leakage into engine APIs
#
# This script verifies that WidgetInternalId is not used in engine-facing APIs.
# Engine code should only use TreeWidgetId for:
# - Event routing
# - Hit-testing
# - Pointer capture
# - Focus management
# - Scene graph overlay nodes

set -e

SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
PROJECT_ROOT="$(cd "$SCRIPT_DIR/.." && pwd)"

echo "SPEC-HAL-087 Stage 4: Checking for WidgetInternalId leakage..."

ERRORS=0

# Check engine files that should ONLY use TreeWidgetId
ENGINE_FILES=(
    "src/core/event.rs"
    "src/core/event_router.rs"
    "src/core/scene.rs"
    "src/core/hit_test.rs"
)

for file in "${ENGINE_FILES[@]}"; do
    filepath="$PROJECT_ROOT/$file"
    if [ -f "$filepath" ]; then
        # Find line number of first #[cfg(test)] or use total lines if not found
        TEST_LINE=$(grep -n "#\[cfg(test)\]" "$filepath" 2>/dev/null | head -1 | cut -d: -f1)
        if [ -z "$TEST_LINE" ]; then
            TEST_LINE=$(wc -l < "$filepath")
        fi

        # Extract non-test portion of the file (everything before #[cfg(test)])
        # Test code is allowed to use WidgetInternalId for mock widgets
        NON_TEST_CONTENT=$(head -n "$((TEST_LINE - 1))" "$filepath" 2>/dev/null)

        # Check for WidgetInternalId in function signatures (public APIs)
        MATCH=$(echo "$NON_TEST_CONTENT" | grep -n "fn.*WidgetInternalId" 2>/dev/null | grep -v "^[[:space:]]*//" || true)
        if [ -n "$MATCH" ]; then
            echo "ERROR: $file contains WidgetInternalId in function signature (non-test code)"
            echo "$MATCH"
            ERRORS=$((ERRORS + 1))
        fi

        # Check for WidgetInternalId in struct fields
        MATCH=$(echo "$NON_TEST_CONTENT" | grep -n ":[[:space:]]*WidgetInternalId" 2>/dev/null | grep -v "^[[:space:]]*//" || true)
        if [ -n "$MATCH" ]; then
            echo "ERROR: $file contains WidgetInternalId in struct field (non-test code)"
            echo "$MATCH"
            ERRORS=$((ERRORS + 1))
        fi
    fi
done

# Check that Widget::id() returns WidgetInternalId (not TreeWidgetId)
WIDGET_ID_SIGNATURE=$(grep -n "fn id(&self)" "$PROJECT_ROOT/src/core/widget.rs" | head -1)
if echo "$WIDGET_ID_SIGNATURE" | grep -q "TreeWidgetId"; then
    echo "ERROR: Widget::id() should return WidgetInternalId, not TreeWidgetId"
    ERRORS=$((ERRORS + 1))
fi

# Check that deprecated WidgetId alias is not used in new code
# (Warnings about deprecated usage are OK but new code should use explicit types)
DEPRECATED_USES=$(grep -rn "use crate::utils::id::WidgetId;" "$PROJECT_ROOT/src" 2>/dev/null | grep -v "^[[:space:]]*//") || true
if [ -n "$DEPRECATED_USES" ]; then
    echo "WARNING: Found deprecated WidgetId usage (should migrate to TreeWidgetId or WidgetInternalId):"
    echo "$DEPRECATED_USES"
fi

if [ $ERRORS -gt 0 ]; then
    echo ""
    echo "FAILED: Found $ERRORS identity model violations"
    exit 1
else
    echo ""
    echo "PASSED: No WidgetInternalId leakage detected in engine APIs"
    exit 0
fi
