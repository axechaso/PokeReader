#include "y_seed_frame.h"
#include "ov.h"
#include <stdatomic.h>
#include <stdint.h>
#include <string.h>

// Luma 3GX already uses this translation SVC for its game hooks.
extern u32 svcConvertVAToPA(const void *VA, bool writeCheck);

static const char frame_prefix[] = "计时帧 ";
enum {
    FRAME_X = OV_LEFT + 3 * 12 + 8,
    FRAME_Y = OV_SECOND_ROW,
    MAX_DIGITS = 10,
};

// The game update and top-screen render callbacks need not be the same thread.
// Serialize the retained overlay surfaces and drawing of the timer region.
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
    u32 physical_base;
} TimerSurface;
// The top screen alternates between two rendered buffers. Retain both so that
// a paused one-frame step updates whichever buffer the LCD is displaying.
static TimerSurface surfaces[2];

// Snapshot the last manual title-pause session, then keep it available after A.
// Capture codes: 0 OK, 1 missing timer row, 2 format/stride/address,
// 3 malformed digits, 4 stale buffer, 5 discard, 99 not captured.
enum {
    D_VALID, D_PAUSE, D_STEPS, D_FINAL, D_BUFFERS, D_CAPTURE_FRAME,
    D_CAPTURE_CODE, D_STRIDE, D_FORMAT, D_DRAWS, D_MAP_FAIL, D_FLUSH_FAIL,
    D_EMPTY_REFRESH, D_PHYSICAL, D_FALLBACK, D_COUNT
};
static u32 diag[D_COUNT];
static bool diag_active;
static u32 capture_code = 99, capture_stride, capture_format, capture_frame = UINT32_MAX;

void y_seed_frame_diag_start(u32 frame)
{
    y_seed_frame_draw_begin();
    memset(diag, 0, sizeof(diag));
    diag_active = true;
    diag[D_VALID] = 1;
    diag[D_PAUSE] = diag[D_FINAL] = frame;
    diag[D_CAPTURE_FRAME] = capture_frame;
    diag[D_CAPTURE_CODE] = capture_code;
    diag[D_STRIDE] = capture_stride;
    diag[D_FORMAT] = capture_format;
    for (unsigned i = 0; i < 2; ++i) {
        if (surfaces[i].framebuffer) {
            ++diag[D_BUFFERS];
            diag[D_PHYSICAL] = surfaces[i].physical_base;
        }
    }
    y_seed_frame_draw_end();
}

void y_seed_frame_diag_step(u32 frame)
{
    y_seed_frame_draw_begin();
    if (diag_active) { ++diag[D_STEPS]; diag[D_FINAL] = frame; }
    y_seed_frame_draw_end();
}

void y_seed_frame_diag_end(void)
{
    y_seed_frame_draw_begin();
    diag_active = false;
    y_seed_frame_draw_end();
}

void y_seed_frame_diag_read(u32 out[15])
{
    y_seed_frame_draw_begin();
    memcpy(out, diag, sizeof(diag));
    y_seed_frame_draw_end();
}

void y_seed_frame_begin_update(u32 frame)
{
    // The caller is the game update hook. Do not pin its identity across
    // resets; synchronization protects the two registered display surfaces.
    y_seed_frame_draw_begin();
    for (unsigned i = 0; i < 2; ++i) {
        if (surfaces[i].framebuffer && frame - surfaces[i].shown_frame > 2) {
            surfaces[i].framebuffer = 0;
            capture_code = 4;
        }
    }
    y_seed_frame_draw_end();
}

void y_seed_frame_discard(void)
{
    y_seed_frame_draw_begin();
    memset(surfaces, 0, sizeof(surfaces));
    capture_code = 5;
    y_seed_frame_draw_end();
}

void y_seed_frame_save(u8 *framebuffer, u32 stride, u32 format, const char *line, u32 color)
{
    // Called with draw_lock held, after the top-screen overlay is complete.
    // Accept the render worker's address as well as the update thread's.
    capture_stride = stride;
    capture_format = format & 0xf;
    if (!line || strncmp(line, frame_prefix, sizeof(frame_prefix) - 1) != 0) {
        capture_code = 1;
        memset(surfaces, 0, sizeof(surfaces));
        return;
    }

    format &= 0xf;
    const uintptr_t addr = (uintptr_t)framebuffer;
    if (format < 1 || format > 3 || stride != (format == 1 ? 3 : 2) * SCREEN_HEIGHT ||
        !addr || (addr & 3) || addr > UINT32_MAX - SCREEN_WIDTH * stride) {
        capture_code = 2;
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
        capture_code = 3;
        memset(surfaces, 0, sizeof(surfaces));
        return;
    }

    unsigned slot;
    if (surfaces[0].framebuffer == addr) slot = 0;
    else if (surfaces[1].framebuffer == addr) slot = 1;
    else if (!surfaces[0].framebuffer) slot = 0;
    else if (!surfaces[1].framebuffer) slot = 1;
    else slot = surfaces[0].shown_frame <= surfaces[1].shown_frame ? 0 : 1;
    // Capture the identity of the framebuffer just presented by the game.
    // Do not map new memory or change its permissions.
    const u32 physical_base = svcConvertVAToPA((const void *)addr, true);
    surfaces[slot] = (TimerSurface){(u32)addr, stride, format, color, (u32)frame, digits, physical_base};
    capture_code = 0;
    capture_frame = (u32)frame;
}

// Some GPU buffers are mapped through VRAM/linear-memory aliases that do
// not appear as a writable process region in QueryMemory. Check the exact
// captured buffer's physical identity and every page of the timer rectangle
// with Luma's write-checked translation instead. Never map or redirect writes.
static bool same_presented_mapping(const TimerSurface *surface, u32 start, u32 end)
{
    const u32 base = surface->framebuffer, physical = surface->physical_base;
    if (!physical || start < base || end <= start ||
        (u64)end > (u64)base + SCREEN_WIDTH * surface->stride)
        return false;
    const u64 first = (u64)physical + (start - base);
    const u64 last = (u64)physical + (end - base);
    const bool vram = first >= 0x18000000u && last <= 0x18600000u;
    const bool fcram = first >= 0x20000000u && last <= 0x30000000u;
    if (!vram && !fcram) return false;
    // Verify the base identity and each virtual page against the original
    // contiguous GPU buffer. A changed, missing, or non-writable page rejects it.
    if (svcConvertVAToPA((const void *)(uintptr_t)base, true) != physical) return false;
    for (u32 va = start;;) {
        if (svcConvertVAToPA((const void *)(uintptr_t)va, true) != physical + (va - base))
            return false;
        const u64 next = ((u64)va & ~0xfffull) + 0x1000;
        if (next >= end) break;
        va = (u32)next;
    }
    return svcConvertVAToPA((const void *)(uintptr_t)(end - 1), true) ==
        physical + (end - 1 - base);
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
    const bool queried_writable = R_SUCCEEDED(svcQueryMemory(&mem, &page, start)) &&
        (mem.perm & MEMPERM_WRITE) && mem.base_addr <= start &&
        (u64)mem.base_addr + mem.size >= end;
    if (!queried_writable) {
        if (!same_presented_mapping(surface, start, end)) {
            if (diag_active) ++diag[D_MAP_FAIL];
            surface->framebuffer = 0;
            return;
        }
        if (diag_active) ++diag[D_FALLBACK];
    }

    // Clear the old digits only. The prefix, other lines, and game stay intact.
    const u32 color = surface->color;
    ovDrawRect(addr, stride, format, FRAME_Y, FRAME_X, 8, (int)cols, 0, 0, 0);
    ovDrawString(addr, stride, format, SCREEN_WIDTH, FRAME_Y, FRAME_X,
                 (color >> 16) & 0xff, (color >> 8) & 0xff, color & 0xff, text);
    const Result flush = svcFlushProcessDataCache(CUR_PROCESS_HANDLE, start, end - start);
    if (diag_active) {
        ++diag[D_DRAWS];
        if (R_FAILED(flush)) ++diag[D_FLUSH_FAIL];
    }
    surface->shown_frame = frame;
    surface->digits = digits;
}

void y_seed_frame_refresh(u32 frame)
{
    y_seed_frame_draw_begin();
    if (diag_active && !surfaces[0].framebuffer && !surfaces[1].framebuffer)
        ++diag[D_EMPTY_REFRESH];
    for (unsigned i = 0; i < 2; ++i) refresh_surface(&surfaces[i], frame);
    y_seed_frame_draw_end();
}
