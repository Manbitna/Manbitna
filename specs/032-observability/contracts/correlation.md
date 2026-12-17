# Contract: request correlation

## Headers

| Header | Direction | Value | Rule |
|---|---|---|---|
| `X-Request-ID` | response, every response | UUID | Made by the Worker. Present on success, refusals, timeouts and error pages. Already true today; this feature adds a test for the API surface and for timeouts. |
| `X-Client-Request-ID` | request | UUID (v4 or v7) | Sent by both apps on every API call. The server logs it as `creq` if it parses as a UUID, otherwise ignores it. It never replaces `X-Request-ID` and is never stored in the audit trail. |

## App behaviour

- The app makes one `X-Client-Request-ID` per call and keeps it until the call ends.
- On any error it reports (crash breadcrumb, handled error), it attaches `client_request_id` and, if a
  response arrived, `request_id`.
- Neither value is shown to school users except on the existing error page.

## Finding a request

Search Workers Logs for `req` (from the response header) or `creq` (from the app). Both land on the one
`ev=request` entry.
