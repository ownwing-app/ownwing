# `packages/crates/stack`: the stack's trust (crate `ownwing-stack`, lib `stack`)

What the core servers share about trusting one another on the stack's one network, which every
extension joins too (`tools/agent/design/ownwing.md` § Trust inside the stack). Used by path from
OwnWing ID, Files, Photos, Calendar, Contacts and `packages/crates/dav`; their Dockerfiles copy it
from the `crates` build context compose.yaml passes.

```rust
// the client's address: X-Real-IP only from the proxy (`OWNWING_PROXY_HOST`), else the connection's
let router = router.layer(axum::middleware::from_fn_with_state(stack::Proxy::from_env(), stack::proxy::layer));
axum::serve(listener, router.into_make_service_with_connect_info::<std::net::SocketAddr>()).await?;
// handlers: the `X-Real-IP` header (rewritten), or the request's `stack::Client` extension

// an internal route: only a caller holding this service's key
let key = stack::ServiceKey::load("contacts");              // /run/service/contacts
if !key.accepts(req.headers()) { /* 403 */ }
// a caller: the key of the service it calls
if let Some((name, value)) = stack::ServiceKey::load("photos").header() { req = req.header(name, value) }
```

- **`proxy`** (feature `proxy`, on by default; axum + tokio): `Proxy` resolves `OWNWING_PROXY_HOST`
  (a name or an address; empty: nobody) in DNS, keeps the answer 30 s, asks again after 2 s for an
  unknown peer that sends `X-Real-IP`, waits at most 1 s, and trusts nobody when it gets no answer.
  `layer` rewrites `X-Real-IP` and adds a `Client { ip, forwarded }`.
- **`service`** (no dependency but `http`): `ServiceKey` reads `/run/service/<service>` (made by
  `./ownwing` in `<OWNWING_DATA>/secrets/service/`, mounted by compose.yaml into that service and its
  callers only), compares in constant time, and is `none` (refuse everything, send nothing) when the
  file is missing or shorter than 32 characters.

Tests: `tools/scripts/agent/cargo.sh packages/crates/stack test` (the `stack` check area).
