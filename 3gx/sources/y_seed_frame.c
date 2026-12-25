#include "y_seed_frame.h"
#include "ov.h"
#include <stdatomic.h>
#include <stdint.h>
#include <string.h>

static const char frame_prefix[] = "计时帧 ";
enum {
    FRAME_X = OV_LEFT + 3 * 12 + 8,
    FRAME_Y = OV_SECOND_ROW,
    MAX_DIGITS = 10,
};

// The game update and top-screen render callbacks need not be the same thread.
// Serialize the retained overlay surfaces and drawing of the timer region.
static atomic_uintptr_t update_thread;
static atomic_flag draw_lock = ATOMIC_FLAG_INIT;

void y_seed_frame_draw_begin(void)
{
    while (atomic_flag_test_and_set_explicit(&draw_lock, memory_order_acquire))
        svcSleepThread(8000000);
}

void y_seed_frame_draw_end(void)
{
    atomic_flag_clear_explicit(&draw_lock, memory_order_release);
}
typedef struct {
    u32 framebuffer;
    u32 stride;
    u32 format;
    u32 color;
    u32 shown_frame;
    unsigned digits;
} TimerSurface;
// The top screen alternates between two rendered buffers. Retain both so that
// a paused one-frame step updates whichever buffer the LCD is displaying.
static TimerSurface surfaces[2];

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
    if (on_update_thread()) {
        y_seed_frame_draw_begin();
        for (unsigned i = 0; i < 2; ++i) {
            if (surfaces[i].framebuffer && frame - surfaces[i].shown_frame > 2)
                surfaces[i].framebuffer = 0;
        }
        y_seed_frame_draw_end();
    }
}

void y_seed_frame_discard(void)
{
    y_seed_frame_draw_begin();
    memset(surfaces, 0, sizeof(surfaces));
    y_seed_frame_draw_end();
}

void y_seed_frame_save(u8 *framebuffer, u32 stride, u32 format, const char *line, u32 color)
{
    // Called with draw_lock held, after the top-screen overlay is complete.
    // Accept the render worker's address as well as the update thread's.
    if (!line || strncmp(line, frame_prefix, sizeof(frame_prefix) - 1) != 0) {
        memset(surfaces, 0, sizeof(surfaces));
        return;
    }

    format &= 0xf;
    const uintptr_t addr = (uintptr_t)framebuffer;
    if (format < 1 || format > 3 || stride != (format == 1 ? 3 : 2) * SCREEN_HEIGHT ||
        !addr || (addr & 3) || addr > UINT32_MAX - SCREEN_WIDTH * stride) {
        memset(surfaces, 0, sizeof(surfaces));
        return;
    }

    const char *number = line + sizeof(frame_prefix) - 1;
    u64 frame = 0;
    unsigned digits = 0;
    while (digits < MAX_DIGITS && number[digits] >= '0' && number[digits] <= '9') {
        frame = frame * 10 + (unsigned)(number[digits] - '0');
        ++digits;
    }
    if (!digits || number[digits] != '\0' || frame > UINT32_MAX) {
        memset(surfaces, 0, sizeof(surfaces));
        return;
    }

    unsigned slot;
    if (surfaces[0].framebuffer == addr) slot = 0;
    else if (surfaces[1].framebuffer == addr) slot = 1;
    else if (!surfaces[0].framebuffer) slot = 0;
    else if (!surfaces[1].framebuffer) slot = 1;
    else slot = surfaces[0].shown_frame <= surfaces[1].shown_frame ? 0 : 1;
    surfaces[slot] = (TimerSurface){(u32)addr, stride, format, color, (u32)frame, digits};
}

static void refresh_surface(TimerSurface *surface, u32 frame)
{
    if (!surface->framebuffer || frame == surface->shown_frame) return;

    u8 number[MAX_DIGITS + 1];
    u8 *text = number + MAX_DIGITS;
    *text = '\0';
    u32 remaining = frame;
    do {
        *--text = (u8)('0' + remaining % 10);
        remaining /= 10;
    } while (remaining);
    const unsigned digits = (unsigned)(number + MAX_DIGITS - text);

    const unsigned cols = 8 * (surface->digits > digits ? surface->digits : digits);
    const u32 addr = surface->framebuffer;
    const u32 stride = surface->stride;
    const u32 format = surface->format;
    const unsigned bpp = format == 1 ? 3 : 2;
    const u32 start = addr + stride * FRAME_X + bpp * (SCREEN_HEIGHT - (FRAME_Y + 7));
    const u32 end = addr + stride * (FRAME_X + cols - 1) + bpp * (SCREEN_HEIGHT - FRAME_Y + 1);
    MemInfo mem;
    PageInfo page;
    if (R_FAILED(svcQueryMemory(&mem, &page, start)) ||
        !(mem.perm & MEMPERM_WRITE) || mem.base_addr > start ||
        (u64)mem.base_addr + mem.size < end) {
        surface->framebuffer = 0;
        return;
    }

    // Clear the old digits only. The prefix, other lines, and game stay intact.
    const u32 color = surface->color;
    ovDrawRect(addr, stride, format, FRAME_Y, FRAME_X, 8, (int)cols, 0, 0, 0);
    ovDrawString(addr, stride, format, SCREEN_WIDTH, FRAME_Y, FRAME_X,
                 (color >> 16) & 0xff, (color >> 8) & 0xff, color & 0xff, text);
    svcFlushProcessDataCache(CUR_PROCESS_HANDLE, start, end - start);
    surface->shown_frame = frame;
    surface->digits = digits;
}

void y_seed_frame_refresh(u32 frame)
{
    if (!on_update_thread()) return;
    y_seed_frame_draw_begin();
    for (unsigned i = 0; i < 2; ++i) refresh_surface(&surfaces[i], frame);
    y_seed_frame_draw_end();
}
