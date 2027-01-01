---
name: feature-demos
description: Plan, record and deliver a short, verified demo of a finished feature in any repository. Use when asked for a feature walkthrough, demo video or screen recording, or when preparing a finished UI change for review.
---

# Feature demos

Deliver a short recording that shows the feature working, not just an attractive
static screen. Keep the procedure portable: discover the current repository,
operating system and available capture tools instead of assuming a particular app,
browser, package manager or workstation.

## Prepare

1. Pick one user-visible outcome and a short sequence, usually 20-60 seconds:
   starting state, meaningful interaction, visible result. Include an important
   edge case only when it helps explain the feature.
2. Use the project's documented local setup and verify the running app belongs to
   the intended checkout. Reuse an already-verified environment unless there is
   evidence it changed. Use a browser-E2E skill when available.
3. Use representative synthetic or explicitly approved data. Avoid exposing
   credentials, customer information, unrelated tabs or desktop notifications.
   Do not send messages, submit applications or cause other external effects
   merely to make a demonstration convincing.

## Record

1. Discover a working capture route before promising a take. Prefer viewport
   recording for a web UI; use screen capture only when browser chrome or another
   application is part of the story. Check headless versus visible-window support.
2. Reuse an available recording skill, such as `screen-record-demo`, where its
   tools match the current environment. Do not copy platform-specific commands
   blindly or install capture/conversion software without permission.
3. Make interactions legible with deliberate pauses and, where supported, a
   synthetic cursor or brief captions. End on a complete, useful result.
4. Finalise the recording using the capture tool's documented lifecycle. Verify
   completion instead of assuming the recorder wrote the file.

## Deliver

- Deliver an actual **MP4**, not a WebM renamed to `.mp4`. Convert with an available
  tool when necessary, then verify decoding before removing intermediates.
- Save it in **`Screenshots` under the current user's home directory**
  (`~/Screenshots` on POSIX systems), unless the user requests another location.
  Create that directory if needed. Do not default to the Desktop.
- Name the file for the feature or ticket. Open or inspect the beginning, middle
  and ending; check duration, framing, readable content and the final state.
- Verify the demonstrated outcome, including persistence after reload where
  relevant. Label mocked data, synthetic cursors and viewport-only capture
  honestly; a video does not prove an integration effect that never occurred.
- Return the final path and a short description. Restore only temporary resources
  created for the recording; preserve the user's sessions and existing setup.

If a newly learned recording procedure is broadly reusable, propose adding it to
a shared toolkit such as ai-toolbox rather than leaving it only in local memory.
Do not publish or install it elsewhere without authorisation.
