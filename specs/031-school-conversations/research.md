# Delivery decisions and pilot budget · 2026-12-16

## Why this split

The existing 005 inbox already owns private thread assignment, exceptional review, notification channels and notice history. Extending those paths preserves the privacy boundary. A separate public thread gives the sender an explicit destination. General-purpose hosted chat would introduce a second permission model and data store. Continuous polling would consume requests even in quiet rooms.

Use a school-scoped Durable Object to route targeted wakes. One foreground connection can cover several rooms. The trade-off is a shared hotspot for a busy school. Measure wake latency, active sockets, batch size and CPU before considering sharding. Each namespace is environment-specific. No inter-school routing.

The pinned worker 0.9.0 API includes State::accept_web_socket, tagged sockets and attachment serialisation. Verify the actual Wasm export and eviction behaviour in staging. [Cloudflare's WebSocket guidance](https://developers.cloudflare.com/durable-objects/best-practices/websockets/) explains why ordinary accept prevents hibernation. Use [SQLite class migrations](https://developers.cloudflare.com/durable-objects/reference/durable-objects-migrations/) on Free, with no application records stored in the object.

## Cost experiment

[Cloudflare's pricing table](https://developers.cloudflare.com/durable-objects/platform/pricing/) lists 100,000 Durable Object requests and 13,000 GB-s per day on Free. Upgrades and internal calls count. Outgoing frames are free. Incoming WebSocket messages count at 20 to 1 for request billing. Idle hibernation eligibility matters. Measure Workers requests, Hyperdrive queries, Neon usage and queue operations separately across all schools and existing workloads.

Illustrative day with 30 readers active for two hours, 300 posts, ten awake readers per post, one refresh request per reader per post, one immediate object call per post, 60 upgrades and reconciliation every five minutes:

- 720 periodic reads plus 3,000 triggered reads, 300 sends and 60 upgrades give 4,080 Worker requests before extra pages, initial reads, fallback, queues and retries.
- 360 object requests before disconnects, invalidations and extra batches. A separate summary and detail request can double the triggered read component.
- Stress case with 500 connected readers receiving 200 posts each gives 100,000 triggered reads alone. Coalesce bursts, prioritise active views, batch summaries and avoid per-recipient queue jobs. A free deployment at this scale is unproven.

Measure the real mix against the shared pilot ceilings of 100k Worker requests, 100k database queries and 10k queue operations per day. Each request must fit 10 ms CPU and 50 subrequests, targeting 5 ms and five database round trips. Capture p95 delivery and catch-up, queue retries, hibernation duration and reconnect spikes. If headroom is insufficient, disable live delivery, back off refresh and retain explicit refresh. Revisit scope and record any paid-tier decision before adoption.
