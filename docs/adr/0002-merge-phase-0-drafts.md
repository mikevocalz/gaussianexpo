# ADR 0002: Merge the Phase 0 draft PRs before hardware verification

**Status:** Accepted (owner approved 2026-12-30). #14, #22 and #23 merged on these terms; hardware checks tracked in #27.
**Date:** 2026-12-30
**Deciders:** repository owner

## Context

Phase 0 of the [API redesign](../../prompts/API_DESIGN_V1.md) requires no open PRs before API work starts. #24, #25 and #26 have merged. Three PRs remain, and all three are drafts:

| PR | What it adds | Its own draft note | CI on the rebuilt branch |
| --- | --- | --- | --- |
| #22 guided capture | `capture/` app (Nitro 0.37.2, D1), guided Studio in `example/`, `sidecar/guided_server.py` | "Pending native builds, hardware capture/audio tests and a consented full fit with local models" | All green, including both native app builds |
| #23 cloud worker | Standalone Rust worker in `cloud/`, `fetchApprovedAvatar` export | "Real model fitting, headset rendering and account pairing still need integration verification" | Rebuilt locally, not pushed yet |
| #14 Ava256 plan | One research doc | "Documentation only; implementation and testing remain outstanding" | Green except an iOS job cancelled in the runner queue |

What's in play:

- **No physical-device run exists for anything in the repo** (rule 8). Code already on `main`, including #21's Avatar Studio, is unverified on hardware too. A hardware bar applied only to these PRs would be one `main` does not meet.
- **The package is unreleased at 0.1.0.** D12 already says the exports added by #23 and #25 land now and are replaced in this redesign.
- **D2 already assumes neither capture flow is verified on hardware.** The photo-picker flow is removed only after guided capture works on a physical phone.
- **Phase 0 requires `security-review` on #22 and #23** because they handle face media and tokens. That review has not been run.
- **Face media destination.** #22 and #23 send captures to a self-hosted HTTPS server that the operator runs. The repository provisions no cloud resources. Approving moves the result and clears staged media, and rejecting deletes the session. Merging deploys nothing and sends nothing on its own, but it does add the code path. Section 9 of the prompt requires the owner's sign-off for this.
- **Every month a branch stays open, it conflicts again.** #22 and #23 had already drifted 19 commits. The redesign (D7, D10) rewrites the loader and drivers these PRs touch, and it is easier on one tree than across three branches.

## Decision

**Option C:** merge #14 now. Merge #22, then #23, once each passes `security-review` with no open high-severity findings. Mark each ready with a comment that lists what is still unverified. Track hardware verification in an issue, not by keeping the PR as a draft.

## Options considered

### Option A: mark all three ready and merge now

| Dimension | Assessment |
| --- | --- |
| Complexity | Low |
| Cost | About an hour of CI per PR |
| Risk | Medium: skips the security review that Phase 0 requires for face media and tokens |
| Fit with the prompt | Partial: meets "no open PRs" but breaks the Phase 0 skills row |

**Pros:** fastest; Phase 0 closes today.
**Cons:** merges an unreviewed media-upload and token path; the exit gate claims a review that never happened.

### Option B: keep them as drafts until hardware verification

| Dimension | Assessment |
| --- | --- |
| Complexity | Low now, high later |
| Cost | Blocks phases 1 to 7 until a device run happens, with no date for one |
| Risk | High drift: every later phase conflicts with these branches |
| Fit with the prompt | Fails the exit gate indefinitely |

**Pros:** respects the drafts' own bar literally.
**Cons:** that bar is higher than `main`'s; the redesign stalls, and these branches will need rebuilding again.

### Option C: review-gated merge (chosen)

| Dimension | Assessment |
| --- | --- |
| Complexity | Medium: one security review per PR |
| Cost | Review time plus CI |
| Risk | Low: the real risk (media and tokens) is reviewed, and hardware gaps are recorded and tracked |
| Fit with the prompt | Full: no open PRs, and the Phase 0 security row is met |

**Pros:** closes Phase 0 without false claims; puts the review where the actual risk is.
**Cons:** hardware behaviour of guided capture and the worker stays unknown until a device run.

## Trade-off analysis

The drafts' notes list two kinds of pending work. **Build verification** is done: native app builds pass in CI on the rebuilt #22. **Hardware and integration verification** cannot happen in CI, and nothing on `main` has had it either, so keeping the PRs open buys no safety. It only moves the drift cost later. The one gap that does matter before merging is the media and token handling. Option A skips it, and Option C reviews it.

## Consequences

- Easier: the redesign works on one tree, and the D7 loader and D10 driver can absorb `fetchApprovedAvatar` and the guided Studio's direct `setExpression` loop.
- Harder: `main` carries a capture and upload path verified on the host only, until a device run.
- To revisit: D2 (remove the photo-picker flow) and the hardware issue, after the first physical-phone and headset run.

## Action items

1. [ ] Owner approves this ADR, including the face-media code path in #22 and #23 (prompt section 9).
2. [ ] Mark #14 ready and merge it after re-running its cancelled iOS job.
3. [ ] Run `security-review` on #22. Fix or record findings, then mark it ready and merge.
4. [ ] Rebuild #23 on the new `main`, force-push it with a lease, run `security-review`, wait for CI, then mark it ready and merge.
5. [ ] Open an issue listing what is still unverified: the hardware capture and audio tests, a consented full fit, real model fitting, headset rendering and account pairing.
6. [ ] Land this ADR with ADR 0001 in the Phase 0 docs PR.
