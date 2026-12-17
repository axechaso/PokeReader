#include "hid.h"
#include <stdatomic.h>
#include <stdint.h>
#include <string.h>

// The game maps HID, but the New 3DS Z buttons are on a separate ir:rst
// ring. Only open it on an explicit G6 mode switch, never at game startup.
static _Atomic(vu32 *) z_ring;

// libctru's IRRST_* functions use this session. The plugin has its own
// libctru instance. The usual irrstInit() requests a blocking session.
extern Handle irrstHandle;

static bool open_z_buttons(u32 *cmd)
{
    Handle srv = *srvGetSessionHandle();
    if (!srv) return false;
    cmd[0] = IPC_MakeHeader(5, 4, 0);
    memcpy(&cmd[1], "ir:rst\0", 8);
    cmd[3] = 6;
    cmd[4] = 1; // Do not wait for an unavailable service or a free session.
    if (R_FAILED(svcSendSyncRequest(srv)) || R_FAILED((Result)cmd[1]) || !cmd[3])
        return false;
    irrstHandle = cmd[3];
    Handle memory = 0, event = 0;
    if (R_FAILED(IRRST_GetHandles(&memory, &event))) goto close_session;

    // This 3GX has a custom crt0 and does not run libctru's allocator setup.
    mappableInit(OS_MAP_AREA_BEGIN, OS_MAP_AREA_END);
    void *page = mappableAlloc(0x98);
    if (!page) goto close_handles;
    u32 addr = (u32)(uintptr_t)page;
    if (R_FAILED(svcMapMemoryBlock(memory, addr, MEMPERM_READ, MEMPERM_DONTCARE)))
        goto free_page;
    if (R_FAILED(IRRST_Initialize(10, 0))) {
        svcUnmapMemoryBlock(memory, addr);
        goto free_page;
    }

    // The plugin lasts until process exit. Keep the session and memory
    // handle across soft resets. Neither input reader needs the event.
    svcCloseHandle(event);
    atomic_store(&z_ring, (vu32 *)page);
    return true;

free_page:
    mappableFree(page);
close_handles:
    svcCloseHandle(event);
    svcCloseHandle(memory);
close_session:
    svcCloseHandle(irrstHandle);
    irrstHandle = 0;
    return false;
}

bool enable_z_buttons(void)
{
    if (atomic_load(&z_ring)) return true;
    s64 info;
    if (svcGetSystemInfo(&info, 0x10001, 0) != 0) return false; // New 3DS on Luma

    // Running on a game thread, preserve its IPC words across the requests.
    u32 *cmd = getThreadCommandBuffer();
    u32 saved[5];
    memcpy(saved, cmd, sizeof(saved));
    bool opened = open_z_buttons(cmd);
    memcpy(cmd, saved, sizeof(saved));
    return opened;
}

u32 read_z_buttons(void)
{
    vu32 *ring = atomic_load(&z_ring);
    if (!ring) return 0;
    // The pause loop must still see fresh input when no frame is presented.
    // Read just the latest sample; ignore C-stick movement and invalid slots.
    u32 slot = ring[4];
    if (slot > 7) return 0;
    if (slot == 0 && (((ring[1] | ring[3]) & 0x80000000u)
        || (ring[0] == ring[2] && ring[1] == ring[3]))) return 0;
    return ring[6 + 4 * slot] & (KEY_ZL | KEY_ZR);
}
