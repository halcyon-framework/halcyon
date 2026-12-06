# SPEC-PM-031 - Deferred availability following a retired concrete mount

**Status** Recorded postmortem under HAL-108 §13.5 and HAL-407.
**Scope** The mounted widget availability executor, not deferred work in other owners.

The original mounted witness replaces a TextField in its existing node. Its
NodeId and TreeWidgetId remain unchanged and its concrete mount retires. An
old pending disable and a fresh read-only request for the replacement share
the old numeric queue key. The original implementation therefore disables
the replacement instead of publishing only its own read-only policy.

Capture the existing concrete mount when enqueuing, coalesce only within
that exact mount, and revalidate membership at the existing cutoff before
owner callbacks and policy publication. Numeric identity can partition the
queue but cannot authorize a successor. A retired request rejects without
transferring policy or interaction to a replacement. Keep the original-source
witness and the corrected mounted assertion. This does not change how an
ordinary live widget is disabled, focused or re-enabled.
