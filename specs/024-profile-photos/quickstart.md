# Validate school profile photos

Start the local demo with the repository's [demo instructions](../../infra/README.md) using fictional data and its local storage adapter.

1. As office, create a student and a staff record with a portrait. Repeat without a portrait. Check both profiles and the initial fallback.
2. Invite an eligible adult or student with a portrait. Accept the invitation, check the account and confirm that the email and public acceptance page omit the photo.
3. Replace and remove a profile's portrait. Check its history, then revisit the original image URL and expect a missing image.
4. Request the same photo as the verified linked guardian, assigned teacher, expired substitute, an unverified guardian, an unrelated guardian, a payer-only role and a different-school office user. Expect access only for the current eligible viewers.
5. Print a mixed batch at actual size, verify dimensions, and scan the printed codes. On Android and iPhone, open and scan a pupil's own card with and without a loaded image.
6. Run `cargo test -p access-tests --test access -- profile_photos::`, the application portrait tests, both mobile test suites, `cargo run -p tokens -- parity`, and the deploy render test. On staging, measure Worker CPU and subrequests and confirm the private bucket and no-store response. Record Arabic school-user review before declaring the feature done.
