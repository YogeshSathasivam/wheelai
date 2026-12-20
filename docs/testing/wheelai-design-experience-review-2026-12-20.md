# WheelAI: design, experience and Orbit review

Date: 2026-12-20. This qualitative review is separate from [the hands-on test findings](windows-hands-on-findings-2026-12-20.md). No product code changes or commits.

## Scope and confidence

Orbit is central to the experience. Its established character design is a constraint: keep its identity, face and silhouette. Suggestions here concern interaction, presentation and motion, not a redesign.

I reviewed Home, the Actions wheel preview, AI, Shortcuts and Settings in light and dark appearances. The invoked action overlay did not appear in captured frames, including a fresh Home attempt. Its live layout, focus, loading, errors and animation remain unverified; recommendations for that surface are hypotheses to test, not findings.

## Overall assessment

The teal and coral palette, rounded cards and Orbit give the utility a friendly, coherent identity. Home combines a shortcut hint, editable practice text, Reset and AI/shortcut status: a useful low-risk starting point. The sidebar makes the main areas easy to locate.

## Orbit and the wheel

In Actions, Orbit sits at the center of a segmented wheel. Selecting a segment moved the coral highlight and updated the adjacent position and action name: Position 1 Rephrase and Position 2 Shorten were observed. The character gives the radial layout a memorable focal point, and the adjacent label makes the current assignment explicit.

The small icons require interpretation and selection relies heavily on color. Test target size and legibility at common scaling. Show names on hover and keyboard focus, use an outline or shape as well as color for selection, and expose accessible names and visible focus. Clarify that this preview configures a position rather than runs an action. Keep the list alternative.

For the live overlay, verify the selected action, focus, cancellation, progress and outcome in context without unnecessarily obscuring the source text. Test keyboard, mouse and screen-reader paths, long names, edge-of-screen placement and list mode. The preview alone cannot establish how these states behave.

## Motion and Orbit

Page navigation briefly crossfaded and dimmed between sections. Settings offers Lively, Calm and Minimal: its copy says Lively celebrates actions and answers taps, Calm gives a gentle nod when an action lands, and Minimal holds still while the face still reacts. This is a thoughtful range of motion preferences, but the live action animations were not visible in capture and their timing was not measured.

Suggested refinement: let Orbit acknowledge selection or completion briefly, but never delay input or hide status behind a celebration. Keep idle motion subtle and non-looping where possible; distinguish working, success and failure with text or icons as well as expression. Offer a preview of each mode, respect system reduced-motion preferences, and verify that Minimal also reduces page transitions. Test proposed timing with users rather than treating it as measured.

## Themes and other surfaces

Light uses a pale, airy surface and soft mint navigation; dark uses deep teal with mint and coral accents. Both retain the same recognizable hierarchy and wheel identity. The dark wheel stands out especially well, while muted helper text and small controls deserve contrast and scaling checks in both themes. These are visual observations, not measured contrast ratios. Appearance was restored to System after comparison.

AI groups the configured provider and additional providers in one place; Shortcuts makes the wheel shortcut and quick-action bindings discoverable. Their dense rows and small secondary copy could benefit from stronger hierarchy and larger click targets. On Home, consider a short visible walkthrough from selection to result, including how to undo and what happens if no text is selected.

## Suggested order

First, directly observe the live Orbit/overlay and investigate the VS Code shortcut case documented in the test findings, where Enter reached the host as a newline rather than producing a rewrite. The cause is unknown. Next, validate wheel labels, focus and selection cues in both presentation modes and themes. Then tune motion across the three preferences without changing Orbit's design, and check legibility, contrast and scaling with users.
