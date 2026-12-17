#include <assert.h>
#include <string.h>
#include "hid.h"

enum { OLD, BUSY, NO_HANDLES, NO_PAGE, MAP_FAILED, INIT_FAILED, READY };
static int scenario;
static u32 ring[0x98 / 4];
static u32 cmd[5] = {7, 8, 9, 10, 11};
static u32 closed, unmapped, requested;
static Handle srv = 1;
Handle irrstHandle;

u32 *getThreadCommandBuffer(void) { return cmd; }
Handle *srvGetSessionHandle(void) { return &srv; }
Result svcGetSystemInfo(s64 *info, u32 type, s32 param)
{
    assert(type == 0x10001 && param == 0);
    *info = 0;
    return scenario == OLD ? -1 : 0;
}
u32 IPC_MakeHeader(u32 id, u32 words, u32 desc)
{
    return (id << 16) | (words << 6) | desc;
}
Result svcSendSyncRequest(Handle handle)
{
    assert(handle == srv && cmd[0] == 0x50100);
    assert(memcmp(cmd + 1, "ir:rst\0", 8) == 0 && cmd[3] == 6 && cmd[4] == 1);
    ++requested;
    cmd[1] = scenario == BUSY ? (u32)-1 : 0;
    cmd[3] = 2;
    return 0;
}
Result IRRST_GetHandles(Handle *memory, Handle *event)
{
    assert(irrstHandle == 2);
    *memory = 3;
    *event = 4;
    return scenario == NO_HANDLES ? -1 : 0;
}
void mappableInit(u32 first, u32 last)
{
    assert(first == OS_MAP_AREA_BEGIN && last == OS_MAP_AREA_END);
}
void *mappableAlloc(size_t size)
{
    assert(size == sizeof(ring));
    return scenario == NO_PAGE ? NULL : ring;
}
void mappableFree(void *page) { assert(page == ring); }
Result svcMapMemoryBlock(Handle handle, u32 addr, u32 perm, u32 other)
{
    assert(handle == 3 && addr == (u32)(uintptr_t)ring);
    assert(perm == MEMPERM_READ && other == MEMPERM_DONTCARE);
    return scenario == MAP_FAILED ? -1 : 0;
}
Result svcUnmapMemoryBlock(Handle handle, u32 addr)
{
    assert(handle == 3 && addr == (u32)(uintptr_t)ring);
    ++unmapped;
    return 0;
}
Result IRRST_Initialize(u32 interval, u8 flags)
{
    assert(interval == 10 && flags == 0);
    return scenario == INIT_FAILED ? -1 : 0;
}
Result svcCloseHandle(Handle h)
{
    assert(h >= 2 && h <= 4 && !(closed & (1u << h)));
    closed |= 1u << h;
    return 0;
}

int main(void)
{
    u32 keys = KEY_A;
    set_key_addr(&keys);
    const u32 original[5] = {7, 8, 9, 10, 11};
    for (scenario = OLD; scenario <= READY; ++scenario) {
        closed = 0;
        assert(get_live_keys() == KEY_A);
        assert(enable_z_buttons() == (scenario == READY));
        assert(memcmp(original, cmd, sizeof(cmd)) == 0);
        assert(closed == (scenario <= BUSY ? 0u : scenario == NO_HANDLES ? 4u :
                          scenario == READY ? 16u : 28u));
    }
    assert(unmapped == 1 && requested == READY);
    assert(enable_z_buttons() && requested == READY);
    ring[6] = KEY_ZL;
    assert(get_live_keys() == KEY_A); // Empty timestamp pair
    ring[0] = 5;
    for (u32 slot = 0; slot < 8; ++slot) {
        ring[4] = slot;
        ring[6 + slot * 4] = KEY_ZL | KEY_ZR | KEY_R | (1u << 26);
        scan_input();
        assert(get_current_keys() == (KEY_A | KEY_ZL | KEY_ZR));
        ring[6 + slot * 4] = KEY_ZR;
        assert(get_live_keys() == (KEY_A | KEY_ZR));
        assert(get_current_keys() == (KEY_A | KEY_ZL | KEY_ZR));
    }
    ring[4] = UINT32_MAX;
    assert(get_live_keys() == KEY_A && keys == KEY_A);
}
