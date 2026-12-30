# Example app UX record

This records phase 6 of the API redesign for `example/`. The design skills listed below were followed as procedures; none are installed in the repository.

## Audiences and top tasks (`user-research`)

| Audience | Top tasks | Where they fail today |
| --- | --- | --- |
| Developer integrating the package | Run the example, see a persona render and move, read how loading, driving and errors work | Errors that only make sense in the source; no sign of which screen talks to which server |
| Person being captured | Pick photos, decide whether to send them, wait for the fit, judge the likeness, save or delete it | Raw error text, a consent prompt with no equal way to decline, no named progress, a failed fit that only shows a sentence |

## States (`design-handoff`)

| Flow | State | What the screen shows | Exits |
| --- | --- | --- | --- |
| Connect | Key entry | Receiver key field, Connect | Connecting |
| | Connecting | Connect button busy, live status | List, or error with the field kept |
| Capture | Choose | "Photo n of 7", one instruction, Choose, Skip on optional steps, Start over, Cancel | Next photo, or Consent after the last |
| | Consent | Photo count, receiver origin, deletion and retention terms, Send for fitting and Don't send at equal size | Uploading, or back to the library |
| Upload | Uploading | "Step 1 of 2", Sending photos, busy indicator | Fitting, or Consent with an error |
| Fit | Fitting | "Step 2 of 2", Building your persona, busy indicator | Review, Failed, or Consent with an error |
| | Failed | Plain explanation, Try again, Choose different photos, Cancel | Consent (photos are only re-sent after confirming again), Choose, library |
| Review | Review | Preview image, who can open it, Save, Retake photos, Delete | Library |
| Library | List | One card per persona with Open and Delete; Delete asks first | Viewer, Deleting |
| | Empty | "No saved personas yet." | Capture |
| Viewer | Showing | Full-bleed persona, current expression, Next expression, hand toggles, Back | Library |
| Studio (guided) | Setup, Preview, Saved | Server and token, animated preview with checklist, saved confirmation | Demo |

## Tokens (`design-system`)

`example/src/ui/theme.ts` holds every colour, spacing step, radius, type style and the 48 pt minimum touch target. Before, `App.tsx`, `Companion.tsx`, `Capture.tsx`, `guided/Action.tsx` and `guided/Studio.tsx` repeated 14 hex values across three unrelated palettes. `example/src/ui/Action.tsx` is the one button, with primary, secondary and danger variants; it replaced two local button components and the stock `Button` in `Capture.tsx`.

## Copy (`ux-copy`)

- `example/src/ui/messages.ts` decides every error sentence. Only errors written for people (`Shown`) pass through. Others map by native error code, HTTP status, timeout or network failure to fixed copy, then to a fallback named by the screen. `messages.test.mjs` checks that raw messages never pass.
- The raw error still goes to the console for developers.
- Prompts name the next action: "Choose front photo", "Send for fitting", "Don't send", "Retake photos", "Delete permanently".

## Accessibility (`accessibility-review`)

- Every button reports `disabled` and `busy` to screen readers, and shows a spinner while busy.
- Touch targets are at least 48 pt, including the receiver key field.
- Screen titles are headers. Status lines and progress are polite live regions, and errors are alerts.
- The persona view has a label that names what it shows. The fit preview image has a label.
- Persona cards say "Persona 1" instead of a bare hex identifier, and their buttons carry hints naming the persona.
- Colour pairs in `theme.ts` meet WCAG AA contrast.

## Mobbin references

| Screen | Reference | Taken |
| --- | --- | --- |
| Capture | [Messenger, verification selfie](https://mobbin.com/flows/d520de00-056d-4fcc-a2d4-a313c57e4a60) | One instruction per step |
| Consent | [Lovi, scanning face](https://mobbin.com/flows/14635960-2a9b-44de-ae51-e1b4b5d42591) | A separate decision with an equal decline |
| Upload and fit | [Tinder, verifying profile](https://mobbin.com/flows/717657be-043c-45a5-be1d-9702d1ea4596) | Named stages with progress |
| Fit failed | [Noom, completing a face scan](https://mobbin.com/flows/b355a1f8-ed03-48fb-b9d9-95e2bb9d30bc) | A plain failure with one retry |
| Review | [Gemini, your avatar](https://mobbin.com/screens/087a6fe2-11d5-4ffe-a7f3-931c9bcbb28a) | Save, retake and delete together, with who can open it |
| Viewer | [Meta Quest, avatar editor](https://mobbin.com/screens/e1ef38fb-a47e-46ef-90fd-d4b1253edc83) | Full-bleed avatar with controls grouped at the bottom |
| Library | [Messages, Memoji picker](https://mobbin.com/screens/bd6f7942-e498-4829-848c-ac9dab3ccc47) | Saved avatars as tiles, create first; planned for the visual pass |

## Not done yet

- `design-critique` and `frontend-design` need screenshots of every screen. CI captures only the demo screen; the capture, library and viewer screens need a receiver and are not yet captured.
- `capture/` (the VisionCamera app on Nitro 0.37.2) is outside this pass.
