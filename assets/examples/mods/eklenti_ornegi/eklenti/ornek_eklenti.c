#include <math.h>
#include <stdint.h>
#include <stdio.h>

#define MANIAN_PLUGIN_API_VERSION 1

enum { PV_NIL, PV_BOOL, PV_NUM, PV_STR, PV_VEC3, PV_HANDLE };

typedef struct PluginValue {
    uint32_t kind;
    uint32_t reserved;
    double x, y, z;
    const char *str;
    uint64_t handle;
} PluginValue;

typedef int32_t (*PluginNativeFn)(const PluginValue *args, uint32_t argc, PluginValue *out);

typedef struct PluginApi {
    uint32_t version;
    uint32_t size;
    void (*log)(const char *msg);
    int32_t (*register_native)(const char *name, PluginNativeFn f);
    int32_t (*fire_event)(const char *name, const PluginValue *args, uint32_t argc);
} PluginApi;

static const PluginApi *api;
static float elapsed;
static int announced;
static char reply[256];

static int32_t fail(PluginValue *out, const char *msg) {
    out->kind = PV_STR;
    out->str = msg;
    return 1;
}

static int32_t mesafe_km(const PluginValue *a, uint32_t n, PluginValue *out) {
    if (n < 2 || a[0].kind != PV_VEC3 || a[1].kind != PV_VEC3) return fail(out, "iki vec3 bekleniyor");
    double dx = a[0].x - a[1].x, dy = a[0].y - a[1].y, dz = a[0].z - a[1].z;
    out->kind = PV_NUM;
    out->x = sqrt(dx * dx + dy * dy + dz * dz) / 1000.0;
    return 0;
}

static int32_t selam(const PluginValue *a, uint32_t n, PluginValue *out) {
    const char *ad = (n > 0 && a[0].kind == PV_STR && a[0].str) ? a[0].str : "yabanci";
    snprintf(reply, sizeof reply, "Merhaba %s, liman seni bekliyor.", ad);
    out->kind = PV_STR;
    out->str = reply;
    return 0;
}

__declspec(dllexport) int32_t manian_plugin_init(const PluginApi *a) {
    if (!a || a->version != MANIAN_PLUGIN_API_VERSION || a->size < sizeof(PluginApi)) return -1;
    api = a;
    if (api->register_native("ornek.mesafe_km", mesafe_km) != 0) return -2;
    if (api->register_native("ornek.selam", selam) != 0) return -2;
    api->log("ornek_eklenti yuklendi");
    return 0;
}

__declspec(dllexport) void manian_plugin_update(float dt) {
    elapsed += dt;
    if (!announced && elapsed > 2.0f) {
        PluginValue v = {0};
        v.kind = PV_NUM;
        v.x = MANIAN_PLUGIN_API_VERSION;
        announced = api->fire_event("eklenti_hazir", &v, 1) == 0;
    }
}

__declspec(dllexport) void manian_plugin_shutdown(void) {
    api = 0;
}
