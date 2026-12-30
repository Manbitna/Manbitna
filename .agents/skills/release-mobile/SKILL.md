---
name: release-mobile
description: Release the next Android and/or iPhone version - pick the bump, write the Arabic store notes, run the release workflow, add the notes to the GitHub release page and hand over the build. Use when asked to release, ship or publish a new version of the phone apps, or to write their store changelog.
argument-hint: "[android|ios|both] [patch|minor|major]"
---

# Release the phone apps

Rules live in `specs/043-mobile-semver-releases/spec.md` and `infra/README.md` ("Versions of the
phone apps", "Release job"). This skill only runs them. Nothing here uploads to a store (FR-008), and
a tag is never moved, reused or deleted: a bad build gets a new patch.

If only the changelog is asked for, stop after step 3.

## 1. Look

```sh
git fetch origin --tags
gh run list --workflow=ci.yml --branch=main -L 1
python3 .github/scripts/mobile_release.py next android patch   # same with ios, minor, major
git log --format='%h %s' android-vX.Y.Z..origin/main -- android locales   # ios: ios-vX.Y.Z, ios
```

- Stop and report if CI on `main` is not green.
- No tag yet for an app means its first release: there is no commit range.
- Nothing but CI, test or refactor commits for an app: say so and ask whether to release it at all.

## 2. Pick the bump

One per app: **major** people must relearn or lose something they use, **minor** a new function or
screen, **patch** fixes and wording only.

## 3. Write the store notes (Arabic)

Readers are guardians, teachers and school directors, not developers. For each app, write what
someone holding **that** phone will notice since its last release.

- A commit title is not evidence. Read the diff or the feature's `spec.md`, and check the change is
  in that app's code. `locales` also carries web-only strings, so a commit can be listed and change
  nothing on the phone.
- Leave out: web-only work, anything behind a flag that is off (for example Flagship), monitoring,
  CI, refactors, security details, spec numbers and English words.
- Modern Standard Arabic, addressing the reader as the listing does (`لمدرستكم`). Use the names the
  app itself shows: look them up in `locales/ar.ftl`.
- One short line per change, starting with `- `, most useful first. Group under `للأولياء`,
  `للمعلّمين`, `للإدارة` only when that helps.
- At most **500 characters** (Google Play's limit; the same text serves the App Store). Count with
  `wc -m`. Too long means drop the least useful lines.
- Only small fixes: `- إصلاحات وتحسينات لجعل التطبيق أسرع وأسهل استعمالًا.` (claim "faster" only if
  it is true).
- First iPhone version: the App Store has no "What's New" field, so write none.

Shape:

```
- يمكنكم الآن مراسلة المدرسة من أي صفحة.
- صار الوصول إلى الرسائل أسهل.
- أصلحنا ظهور أزرار العناوين على الهاتف.
```

**Stop and ask.** Show, per app: next version, bump and why, the Arabic text, and a one-line English
gloss of each line. Wait for a clear yes. Start nothing before it: the workflow creates a public tag
and release page.

## 4. Release

Save each approved text to a scratch file `notes-<app>-ar.txt`, then:

```sh
gh workflow run android-release.yml --ref main -f bump=<bump>   # ios-release.yml for iPhone
gh run list --workflow=android-release.yml -L 1                 # take the new run id
gh run watch <run-id> --exit-status
```

If the run fails there is no tag and no release (043 US1.2): report the failing step, do not retry
blindly.

## 5. GitHub release page

Put the store text above the generated commit list; keep the list (FR-005).

```sh
git fetch --tags
tag=<android-vX.Y.Z or ios-vX.Y.Z>
{ printf '## ما الجديد\n\n'; cat notes-<app>-ar.txt; printf '\n\n## Changes\n\n'
  gh release view "$tag" --json body -q .body; } > body.md
gh release edit "$tag" --notes-file body.md
```

## 6. Hand over

**Android**: `gh run download <run-id> -D android/build/release` (git-ignored). Give the founder the `.aab` path and the
notes wrapped for the Play Console field, to upload to the internal testing track by hand:

```
<ar>
...
</ar>
```

**iPhone**: archive the tag in a clean worktree (ask for the Team ID; never commit it):

```sh
git worktree add --detach <scratch>/ios-release ios-vX.Y.Z
<scratch>/ios-release/ios/scripts/archive.sh <TEAM_ID>
```

The founder opens the printed `.xcarchive`, chooses Distribute App and pastes the notes into "What's
New". Run `ios/scripts/upload-symbols.sh` on the same archive. Keep the worktree until the upload is
done: the archive is inside it.

Finish with: versions and build numbers, release page links, file paths, and what is still manual.
