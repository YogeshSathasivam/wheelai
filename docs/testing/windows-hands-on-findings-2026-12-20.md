# WheelAI: Windows hands-on test findings

Date: 2026-12-20. Audience: an engineer or AI agent improving the local development build. This is a manual, synthetic-data report, not a release certification. This testing made no product code changes or commits.

## Executive summary

The selection-to-rewrite flow worked in several Notepad and Home practice cases using the list presentation. Critical facts survived these individual outputs, and a selected middle line was replaced without touching its neighbors. Custom-action validation, creation, editing and two-step deletion worked in the tested path. An earlier exploratory rewrite shifted a Friday deadline to the end of the weekend; the action and sequence were not fully controlled.

Highest-priority investigation: in VS Code, the shortcut followed by Enter produced a normal newline in both wheel and list modes, not a rewrite. The overlay was not captured, so the cause is unknown. Enter reaching the host can replace a selection; undo restored the synthetic input. Reproduce with direct observation before assigning a root cause.

## Environment and limitations

Windows local development build, with Home showing a configured Qwen model and Ctrl+Shift+Space shortcut as working. Exact build revision, Windows version and model version were not recorded. Tests used synthetic text in Notepad, Home practice and an untitled VS Code editor; results are samples, not statistical reliability or accuracy measurements.

The action overlay was absent from captured frames. The tester could observe host text and settings, but not independently verify action labels, focus, loading, errors or wheel visuals. The inferred Shorten and Fix grammar labels below are based on output and key sequence, not a visible menu. List mode was restored to off and the temporary custom action removed.

## Observed workflows

Notepad, default list action: select “Please don't cancel order #123. The deadline is Friday at 9:30 AM; the budget is $25.50. Thank you!”, invoke Ctrl+Shift+Space and Enter. Output: “Please do not cancel order #123. The deadline is Friday at 9:30 AM, and the budget is $25.50. Thank you!” Negation, identifier, day, time and amount survived. Ctrl+Z restored the original selection.

Notepad, inferred Shorten: after undo, invoke the shortcut, Down and Enter. Output: “Don't cancel order #123. Deadline: Friday 9:30 AM. Budget: $25.50.” The critical facts survived. In a separate three-line case, selecting only “he dont like apples and she go yesterday.” between KEEP BEFORE and KEEP AFTER, then using shortcut, Down twice and Enter yielded “He doesn't like apples and she went yesterday.” Both sentinel lines remained intact.

Cancellation and empty selection: with the three-line result selected, shortcut then Escape left text and selection unchanged. With the caret at the end and no selection, shortcut produced no visible change; Enter inserted a normal newline. Because the overlay was not captured, any no-selection message or state cannot be assessed.

Unicode in Notepad: “Meet José at Café Müller on Friday at 5:30 PM. 你好, 世界!” was unchanged after about 11 seconds on the first attempt; pending, failed or unactivated could not be distinguished. After dismissing and retrying, the output was “Please meet José at Café Müller on Friday at 5:30 PM. 你好, 世界!” about four seconds after Enter. This is a successful retry, not proof of a Unicode defect or a latency guarantee.

First-time practice: select the Home sample and invoke shortcut then Enter in list mode. It was rewritten into a polished message about designs and a header; the configured model and shortcut status remained shown as working. Reset replaced that result with “hey, i looked at the new designs and they mostly look fine but the header feels off. can we chat tmrw?” The earlier sample may have been pre-edited, so the difference is not a confirmed defect.

Customization: in Actions, a name alone failed to add and displayed “Add a name and an instruction.” Adding QA Test with “Convert the text into a concise checklist.” created an enabled row. Edit repopulated the form; updating the name to QA Checklist changed the row and cleared the form. Delete first asked for a second click, then removed the row. Execution of the custom action was not tested.

VS Code compatibility candidate: in an untitled editor select “Please do not deploy build 42 before Friday. Contact José at 9:30 AM if the check fails.” With list off, press Ctrl+Shift+Space then Enter. The selection became a normal newline. Undo restored it. Repeating after enabling list mode produced the same result. The overlay was not captured. Shortcut conflict, activation/focus and supported keys remain hypotheses; do not assume a particular cause.

## Prioritized handoff

P1 — activation and selection safety. Reproduce the VS Code case with the overlay directly visible, record app/build versions, shortcut registration and focus, and compare Notepad, VS Code and a browser editor in wheel and list modes. Check for a host shortcut conflict and elevation mismatch. Expected: a recognized invocation gives unmistakable feedback; choosing an action affects only the selected range; cancellation or failure leaves it unchanged and undo restores any replacement.

P1 — state and recovery. The inconclusive first Unicode attempt illustrates why waiting, failure and non-activation must be distinguishable. Verify visible and accessible states for no selection, selection captured, action chosen, processing, success, timeout and error. Acceptance: no silent overwrite on error; a user can cancel, retry and recover the original text, with clear next steps and no accidental duplicate application.

P2 — trust in meaning. Build a repeatable corpus containing negations, identifiers, dates, amounts, names, accented and non-Latin text, punctuation and multiline boundaries. Compare the result against input for semantic changes, not just fluency. Include a review or undo affordance and test that users understand when replacement occurs. The observed passes are examples, not a guarantee that every model output preserves facts.

P2 — distinctive, inclusive experience. Keep the friendly wheel and mascot as recognizable elements while making action names, selection state and consequences clear. Test first-time discovery from Home through a real external editor, then repeat use with mouse and keyboard. Validate legible contrast, focus indication, target sizes, screen-reader names and parity between wheel and list; these accessibility and visual properties were not verified in this session.

P2 — customization. Preserve the clear missing-field message and two-step delete protection. Next, execute a custom action end to end, verify its instruction and enabled state survive restart, and test editing, disabling, ordering, duplicate names and deletion by keyboard as well as pointer. Acceptance: validation identifies what is missing, saved changes are reflected in the chooser, and a deleted or disabled action cannot be invoked.

## Remaining coverage and agent plan

Not covered: clean installation and initial provider setup, other built-in actions, custom-action execution, settings persistence across restart, browser and rich-text editors, long selections and formatting, IME and right-to-left text, offline/provider errors, slow or repeated requests, multi-monitor and scaling, screen readers and high contrast. Also not measured: success rate, latency distribution, memory, privacy behavior or release-build stability.

For a complete next pass, use distinct personas: a first-time user finding and completing the flow; a frequent writer performing consecutive edits and undo; a multilingual user checking meaning and encoding; a developer in VS Code; a keyboard or assistive-technology user; and a power user creating and running an action. Record steps, versions, expected and observed outcomes, and screenshots or logs that actually capture the overlay. The single retry above is not a stress test.

Implementation handoff: inspect the current working tree and preserve unrelated changes. Locate the shortcut, overlay, selection capture and replacement paths; reproduce the candidate before changing them. Add focused regression coverage for the confirmed behavior and the failure path, then manually rerun the cross-app and persona matrix. Record what was fixed, what passed, environmental details and any unresolved limitations rather than treating an unobserved overlay state as a diagnosis.

## Additional exploratory observation: deadline drift

In an earlier exploratory Notepad run, “hey, can you send me the notes by friday? thanks!” became “Please share the notes with me before the weekend is over. I appreciate your help!” The deadline changed materially. This run involved two shortcut attempts and a click while the overlay was not visible, so the selected action and exact activation sequence are uncertain. Treat this as an observed semantic-risk example, not a controlled reproduction; repeat with a single clearly identified action and compare deadlines.
