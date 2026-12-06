# Routing decisions

| Decision | Why | Alternative not taken |
|---|---|---|
| Use short role paths on the school host (2026-12-06) | The host already identifies the school. | Keeping the old paths as canonical would repeat the school name in every URL. |
| Keep `__Host-mb_session` | The browser does not send one school's session to a sibling host. | A domain-wide cookie would also reach demo and staging. |
| Resolve a public hostname by exact slug only | Row-level security intentionally hides schools before sign-in. | A directory endpoint, table-wide grant or setting a tenant from the hostname would expand access. |
| Production wildcard **route** plus proxied DNS | [Custom Domains](https://developers.cloudflare.com/workers/configuration/routing/custom-domains/) require exact names; [Routes](https://developers.cloudflare.com/workers/configuration/routing/routes/) support wildcard and more-specific no-script exclusions. | One custom domain per school requires a deployment for every new school. |

`demo` and `staging` have their own Workers. `send` and `rsend` belong to the mail provider.
Reserve `www` for the platform. Nested names are not school addresses.
