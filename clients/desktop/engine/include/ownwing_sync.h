// OwnWing's sync engine, for the Mac app and its File Provider (clients/desktop/engine/src/ffi.rs).
// Link libownwing_sync.a (clients/desktop/mac/scripts/build-engine.sh builds it for arm64 and x86_64).
//
// One handle per account; one call with JSON in and out:
//   {"ok": <answer>} or {"error": {"code": "signed_out" | "offline" | "forbidden" | ..., "message": "..."}}
// The methods and their arguments are listed on `call` in ffi.rs. Calls may block on the network:
// make them off the main thread. Free every answer with ow_string_free.
#ifndef OWNWING_SYNC_H
#define OWNWING_SYNC_H

#include <stdbool.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef struct OwEngine OwEngine;

// The keychain (the refresh token lives there, never in the engine's database). `get` returns a
// string allocated by the app (freed through `free`) or NULL. Called from any thread.
typedef struct {
    void *ctx;
    char *(*get)(void *ctx, const char *key);
    bool (*set)(void *ctx, const char *key, const char *value);
    bool (*remove)(void *ctx, const char *key);
    void (*free)(void *ctx, char *s);
} OwSecretStore;

// config_json: {"idUrl", "dbPath", "deviceName", "deviceKind": "mac", "conflictTemplate"?, "filesUrl"?,
// "filesAudience"?}. NULL when it doesn't parse.
OwEngine *ow_engine_new(const char *config_json, OwSecretStore store);
void ow_engine_free(OwEngine *engine);
char *ow_engine_call(OwEngine *engine, const char *method, const char *args_json);
// Follows Files' change stream (blocks until it ends); `changed(ctx)` after each change that
// brought the mirror something new. Answers like ow_engine_call.
char *ow_engine_watch(OwEngine *engine, void (*changed)(void *ctx), void *ctx);
void ow_string_free(char *s);

#ifdef __cplusplus
}
#endif

#endif
