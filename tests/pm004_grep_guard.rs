Two corrections. Important.

1️⃣ Debug assertion is still wrong

He reintroduced the runtime condition:

if scroll_x != 0.0 || scroll_y != 0.0 {

You explicitly removed that.

Contract invariants must not depend on runtime scroll state.

Tell him to remove that if block entirely.

The assertion must always run in debug, regardless of scroll:

#[cfg(debug_assertions)]
{
debug_assert!(
path_draw.transform[2].abs() < 0.001
&& path_draw.transform[5].abs() < 0.001,
"RFC-PM-004: PathDraw transform contains pre-applied translation \
         (tx={:.1}, ty={:.1}) before add_path scroll application. \
         Scroll translation must be applied exactly once in add_path.",
path_draw.transform[2],
path_draw.transform[5]
);
}

No scroll checks. Ever.

⸻

2️⃣ Grep guard is too permissive

This condition:

!body.contains("apply_scroll_to_rect(") || body.contains("// No radius or transparent")

This is a loophole.

It allows apply_scroll_to_rect( as long as a comment exists.

That defeats the whole point of a structural guard.

Fix:
•	Strictly forbid apply_scroll_to_rect( in add_rounded_border
•	In add_rounded_rect, allow it only inside the fallback branch.

Simpler and safer:

Split the function at if radius > 0.0 and only inspect the path branch.

No OR logic.
No comment-based exemptions.

⸻

Everything else is solid.

Fix those two things before committing.
