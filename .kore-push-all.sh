#!/bin/bash

##############################################################################
# KORE Studio - Complete Branch Push Script (All 37 branches)
#
# This script pushes ALL 37 branches to GitHub
# Usage: bash .kore-push-all.sh
#
# Requires: GitHub authentication configured (SSH or token)
##############################################################################

set +e  # Don't exit on error - log all failures

REPO_PATH="c:\\Users\\skathera\\Downloads\\U-Aru"
cd "$REPO_PATH" || exit 1

timestamp=$(date '+%Y-%m-%d %H:%M:%S')

# Log header
{
  echo ""
  echo "==============================================================="
  echo "KORE Studio - Complete Branch Push"
  echo "Started: $timestamp"
  echo "==============================================================="
} | tee -a .kore-push-record.txt

# All 37 branches
branches=(
  # Feature branches (25)
  "feature/anim-tools"
  "feature/animation"
  "feature/assetlib"
  "feature/audio"
  "feature/camera"
  "feature/characters"
  "feature/compositing"
  "feature/crowds"
  "feature/dynamics"
  "feature/foundation"
  "feature/graph"
  "feature/hair-cloth"
  "feature/lighting"
  "feature/lighting-opt"
  "feature/materials"
  "feature/modeling"
  "feature/particle-inst"
  "feature/pipeline"
  "feature/procgen"
  "feature/rendering-compositing"
  "feature/rigging"
  "feature/sculpting"
  "feature/sim-cache"
  "feature/story"
  "feature/usd"
  "feature/worlds"

  # Studio branches (11)
  "kore-studio"
  "studio-killer-l2"
  "studio-merge-wave1"
  "studio-merge-wave2"
  "studio-p4a-audio-mp4"
  "studio-p4b-layers-ui"
  "studio-p5-light"
  "studio-p5-rig"
  "studio-p5-world"
  "studio-story-previs"
  "studio-uses-killer-scene"
)

# Note: Intentionally excluding 'main' to avoid accidental pushes to master

success_count=0
fail_count=0
skip_count=0

echo "Total branches to process: ${#branches[@]}"
echo ""

for i in "${!branches[@]}"; do
  branch="${branches[$i]}"
  num=$((i + 1))

  # Check if branch exists
  if ! git rev-parse --verify "$branch" >/dev/null 2>&1; then
    skip_count=$((skip_count + 1))
    echo "[$num/${#branches[@]}] SKIP: $branch (not found locally)"
    echo "[$timestamp] [$num/${#branches[@]}] SKIP: $branch (not found)" >> .kore-push-record.txt
    continue
  fi

  # Attempt push
  echo "[$num/${#branches[@]}] Pushing: $branch..."

  # Capture output
  output=$(git push origin "$branch" 2>&1)
  exit_code=$?

  if [ $exit_code -eq 0 ]; then
    success_count=$((success_count + 1))
    echo "[$num/${#branches[@]}] ✓ SUCCESS: $branch"
    echo "[$timestamp] [$num/${#branches[@]}] SUCCESS: $branch" >> .kore-push-record.txt
  else
    fail_count=$((fail_count + 1))
    echo "[$num/${#branches[@]}] ✗ FAILED: $branch"
    echo "  Error: $(echo "$output" | head -1)"
    echo "[$timestamp] [$num/${#branches[@]}] FAILED: $branch" >> .kore-push-record.txt
    echo "  Error: $(echo "$output" | head -3)" >> .kore-push-record.txt
  fi
done

# Summary
end_timestamp=$(date '+%Y-%m-%d %H:%M:%S')
{
  echo ""
  echo "==============================================================="
  echo "PUSH SUMMARY"
  echo "==============================================================="
  echo "Completed: $end_timestamp"
  echo "  Successful: $success_count"
  echo "  Failed: $fail_count"
  echo "  Skipped: $skip_count"
  echo "  Total: $((success_count + fail_count + skip_count))"
  echo ""

  if [ $fail_count -gt 0 ]; then
    echo "⚠ WARNING: $fail_count branches failed to push"
    echo "Common causes:"
    echo "  - GitHub authentication not configured"
    echo "  - Personal Access Token expired"
    echo "  - SSH key not loaded"
    echo "  - Network connectivity issue"
    echo ""
    echo "Troubleshooting:"
    echo "  1. Test: git ls-remote origin"
    echo "  2. Configure auth: bash .kore-auth-setup.sh"
    echo "  3. Retry: bash .kore-push-all.sh"
  else
    echo "✓ All branches pushed successfully!"
  fi
  echo ""
} | tee -a .kore-push-record.txt

exit $fail_count
