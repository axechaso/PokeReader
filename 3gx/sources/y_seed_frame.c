#include "y_seed_frame.h"
#include "ov.h"
#include <stdatomic.h>
#include <stdint.h>
#include <string.h>

static const char frame_prefix[] = "Seed frame: ";
enum {
    FRAME_X = 12 + 8 * (sizeof(frame_prefix) - 1),
    FRAME_Y = 26,
    MAX_DIGITS = 10,
};

// The retained surface is only accessed by the thread that runs the game loop.
// A different render thread can still draw the normal overlay in its frame hook.
static atomic_uintptr_t update_thread;
static struct {
    u32 framebuffer;
    u32 stride;
    u32 format;
    u32 color;
    u32 shown_frame;
    unsigned digits;
} last_draw;

static bool on_update_thread(void)
{
    const uintptr_t owner = atomic_load(&update_thread);
    return owner && owner == (uintptr_t)getThreadCommandBuffer();
}

void y_seed_frame_begin_update(u32 frame)
{
    if (atomic_load(&update_thread) == 0) {
        uintptr_t unset = 0;
        atomic_compare_exchange_strong(&update_thread, &unset, (uintptr_t)getThreadCommandBuffer());
    }
    // A normal display can skip an update. Keep its last surface briefly, and
    // drop it if there is no recent matching overlay or the frame clock resets.
    if (on_update_thread() && last_draw.framebuffer && frame - last_draw.shown_frame > 2)
        last_draw.framebuffer = 0;
}

void y_seed_frame_discard(void)
{
    if (on_update_thread()) last_draw.framebuffer = 0;
}

void y_seed_frame_save(u8 *framebuffer, u32 stride, u32 format, const char *line, u32 color)
{
    if (!on_update_thread()) return;
    last_draw.framebuffer = 0;
    if (!line || strncmp(line, frame_prefix, sizeof(frame_prefix) - 1) != 0) return;

    format &= 0xf;
    if (format < 1 || format > 3 || stride != (format == 1 ? 3 : 2) * SCREEN_HEIGHT) return;
    const uintptr_t addr = (uintptr_t)framebuffer;
    if (!addr || (addr & 3) || addr > UINT32_MAX - SCREEN_WIDTH * stride) return;

    const char *number = line + sizeof(frame_prefix) - 1;
    u64 frame = 0;
    unsigned digits = 0;
    while (digits < MAX_DIGITS && number[digits] >= '0' && number[digits] <= '9') {
        frame = frame * 10 + (unsigned)(number[digits] - '0');
        ++digits;
    }
    if (!digits || number[digits] != '\0' || frame > UINT32_MAX) return;

    last_draw.framebuffer = (u32)addr;
    last_draw.stride = stride;
    last_draw.format = format;
    last_draw.color = color;
    last_draw.shown_frame = (u32)frame;
    last_draw.digits = digits;
}

void y_seed_frame_refresh(u32 frame)
{
    if (!on_update_thread() || !last_draw.framebuffer || frame == last_draw.shown_frame) return;

    u8 number[MAX_DIGITS + 1];
    u8 *text = number + MAX_DIGITS;
    *text = '\0';
    u32 remaining = frame;
    do {
        *--text = (u8)('0' + remaining % 10);
        remaining /= 10;
    } while (remaining);
    const unsigned digits = (unsigned)(number + MAX_DIGITS - text);

    const unsigned cols = 8 * (last_draw.digits > digits ? last_draw.digits : digits);
    const u32 addr = last_draw.framebuffer;
    const u32 stride = last_draw.stride;
    const u32 format = last_draw.format;
    const unsigned bpp = format == 1 ? 3 : 2;
    const u32 start = addr + stride * FRAME_X + bpp * (SCREEN_HEIGHT - (FRAME_Y + 7));
    const u32 end = addr + stride * (FRAME_X + cols - 1) + bpp * (SCREEN_HEIGHT - FRAME_Y + 1);
    MemInfo mem;
    PageInfo page;
    if (R_FAILED(svcQueryMemory(&mem, &page, start)) ||
        !(mem.perm & MEMPERM_WRITE) || mem.base_addr > start ||
        (u64)mem.base_addr + mem.size < end) {
        last_draw.framebuffer = 0;
        return;
    }

    // Clear the old digits only. The prefix, other lines, and game stay intact.
    const u32 color = last_draw.color;
    ovDrawRect(addr, stride, format, FRAME_Y, FRAME_X, 8, (int)cols, 0, 0, 0);
    ovDrawString(addr, stride, format, SCREEN_WIDTH, FRAME_Y, FRAME_X,
                 (color >> 16) & 0xff, (color >> 8) & 0xff, color & 0xff, text);
    svcFlushProcessDataCache(CUR_PROCESS_HANDLE, start, end - start);
    last_draw.shown_frame = frame;
    last_draw.digits = digits;
}
