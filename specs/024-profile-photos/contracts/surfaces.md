# Profile photo integration

- Student enrolment, staff creation and admin invitations add optional `photo` to their existing forms and JSON inputs. Browser forms post multipart with the existing text fields and one JPEG file, or send their legacy encoding when no image is selected. JSON clients use the `PortraitInput` in [OpenAPI](openapi.yaml).
- Student, family and staff detail responses and a pupil's own attendance-card response can carry a bounded base64 JPEG as `photo`. Student and family detail responses also expose the current `photo_revision` for revocable media URLs. The corresponding record must be authorised before bytes are read.
- Web uses a same-origin school route under its existing role prefix. Its authenticated GET resolves the same record as the API. Office edit forms use the existing CSRF checks. All image responses lack persistent caches.
- Invitation photos are bound to an existing same-school person and eligible student, teacher or office role in the same committed operation as the invitation. Existing queued and revoked invitations carry no file data.
- The attendance-card print layout places the portrait on the name and number side, keeping the QR image and quiet zone unchanged. Regular directory exports omit photos.
