#include <assert.h>
#include <string.h>
#include "hid.h"
#include "ov.h"
#include "pause_controls.h"
#include "pokereader.h"
#include "y_seed_frame.h"

static const u64 pokemon_y = 0x0004000000055E00ULL;
static const u64 pokemon_x = 0x0004000000055D00ULL;
static const u32 mode_chord = KEY_DDOWN | KEY_Y;
static const u32 pause_chord = KEY_L | KEY_R;
static const u32 *samples;
static size_t samples_left;
static u32 overlay_keys, previous_overlay_keys;
static u32 completed;

static void script_input(const u32 *new_samples, size_t count)
{
    assert(samples_left == 0);
    samples = new_samples;
    samples_left = count;
}

#define INPUT(...) script_input((const u32[]){__VA_ARGS__}, sizeof((const u32[]){__VA_ARGS__}) / sizeof(u32))

u32 get_live_keys(void)
{
    assert(samples_left > 0);
    --samples_left;
    return *samples++;
}

void scan_input(void)
{
    previous_overlay_keys = overlay_keys;
    overlay_keys = get_live_keys();
}

u32 get_current_keys(void) { return overlay_keys; }
u32 get_previous_keys(void) { return previous_overlay_keys; }

void set_menu_press(u32 key)
{
    previous_overlay_keys = 0;
    overlay_keys = key;
}

static u32 menu_edge(u32 held)
{
    previous_overlay_keys = overlay_keys;
    overlay_keys = held;
    sample_pause_controls();
    return overlay_keys & ~previous_overlay_keys;
}

void svcSleepThread(s64 ns) { assert(ns == 8000000 || ns == 50000000); }

static bool update(void)
{
    const bool confirmation = y_before_update(completed);
    assert(samples_left == 0);
    ++completed;
    return confirmation;
}

static void test_single_update_and_confirm_once_per_a_hold(void)
{
    init_pause_controls(pokemon_y);
    enable_y_logic_pause();
    completed = 391;

    INPUT(mode_chord);
    assert(!update());
    assert(host_g6_pause_mode() == 1);
    INPUT(mode_chord);
    assert(!update());
    assert(host_g6_pause_mode() == 1);

    // Holding L+R or releasing L while holding R must leave the game paused.
    INPUT(pause_chord, pause_chord, KEY_R, 0, KEY_A | KEY_R);
    assert(update());
    assert(completed == 394);
    wait_if_paused(); // No lower-screen wait may swallow the step.

    // The next gameplay callback must wait for a fresh R transition.
    INPUT(KEY_A | KEY_R, KEY_A | KEY_R, KEY_A, KEY_A | KEY_R);
    assert(!update());
    assert(completed == 395);
    wait_if_paused();

    // An L press can resume, but the same A hold has already confirmed.
    INPUT(KEY_A | KEY_R, KEY_A | KEY_R, KEY_A, KEY_A | KEY_L);
    assert(!update());
    assert(completed == 396);
    INPUT(KEY_A | KEY_L);
    assert(!update());

    // With a fresh A hold, pressing L while paused signals confirmation.
    INPUT(pause_chord, 0, KEY_A | KEY_L);
    assert(update());
    INPUT(KEY_A | KEY_L);
    assert(!update());
}

static void test_paused_down_and_a_also_reach_the_menu(void)
{
    init_pause_controls(pokemon_y);
    enable_y_logic_pause();
    completed = 393;
    INPUT(mode_chord);
    assert(!update());
    INPUT(pause_chord, KEY_R, 0, KEY_DUP, 0, mode_chord, KEY_DDOWN, 0, KEY_DDOWN);
    assert(!update() && completed == 395);
    assert(menu_edge(KEY_DDOWN) == KEY_DDOWN && host_g6_step_down());
    assert(menu_edge(KEY_DDOWN) == 0 && !host_g6_step_down());

    // Only the logic loop sees the release. Holding Down must not auto-step.
    INPUT(KEY_DDOWN, KEY_DDOWN, 0, KEY_DDOWN);
    assert(!update() && completed == 396);
    assert(menu_edge(KEY_DDOWN) == KEY_DDOWN && host_g6_step_down());
    assert(menu_edge(KEY_DDOWN) == 0 && !host_g6_step_down());

    // The game skips a draw between Down and A. Both edges must survive in order.
    INPUT(KEY_DDOWN, 0, KEY_DDOWN);
    assert(!update() && completed == 397);
    INPUT(KEY_DDOWN, 0, KEY_A);
    assert(update() && completed == 398);
    assert(menu_edge(0) == KEY_DDOWN && host_g6_step_down());
    assert(menu_edge(0) == KEY_A && !host_g6_step_down());
    assert(menu_edge(0) == 0);
    INPUT(0);
    assert(!update());
    wait_if_paused();
}

static void test_mode_switch_only_while_running(void)
{
    init_pause_controls(pokemon_y);
    enable_y_logic_pause();
    completed = 0;
    overlay_keys = KEY_START | KEY_SELECT;
    previous_overlay_keys = 0;
    sample_pause_controls();

    INPUT(mode_chord, 0, KEY_SELECT);
    wait_if_paused();
    assert(samples_left == 0 && host_g6_pause_mode() == 0);
    INPUT(mode_chord);
    assert(!update() && host_g6_pause_mode() == 0);
    INPUT(0, KEY_START);
    wait_if_paused();
    assert(samples_left == 0);

    INPUT(0);
    assert(!update());
    INPUT(mode_chord);
    assert(!update() && host_g6_pause_mode() == 1);
    INPUT(pause_chord, 0, mode_chord, 0, KEY_R);
    assert(!update() && host_g6_pause_mode() == 1);
    // Even at the next step boundary the mode remains locked.
    INPUT(mode_chord, KEY_DDOWN, 0, KEY_L);
    assert(!update() && host_g6_pause_mode() == 1);
    INPUT(mode_chord);
    assert(!update() && host_g6_pause_mode() == 0);
    wait_if_paused();
}

static void test_other_titles_still_step_at_the_bottom_screen(void)
{
    init_pause_controls(pokemon_x);
    overlay_keys = mode_chord;
    previous_overlay_keys = 0;
    sample_pause_controls();
    assert(host_g6_pause_mode() == 1);
    assert(!y_before_update(0)); // Y-only gate has not been enabled.

    overlay_keys = pause_chord;
    previous_overlay_keys = 0;
    sample_pause_controls();
    INPUT(pause_chord, KEY_R, 0, KEY_R);
    wait_if_paused();
    assert(samples_left == 0);
    INPUT(KEY_R, 0, mode_chord, 0, KEY_DUP, 0, KEY_DDOWN);
    wait_if_paused();
    assert(samples_left == 0);
    assert(menu_edge(KEY_DDOWN) == KEY_DDOWN);
    INPUT(KEY_DDOWN, 0, KEY_A);
    wait_if_paused();
    assert(samples_left == 0);
    assert(menu_edge(KEY_A) == KEY_A);
    assert(menu_edge(KEY_A) == 0);
    wait_if_paused();

    assert(menu_edge(pause_chord) == pause_chord);
    INPUT(pause_chord, 0, KEY_L);
    wait_if_paused();
    assert(samples_left == 0);
    wait_if_paused();
}

static const u32 fb = 0x18100000;
static u32 current_thread;
static u32 tls_commands[2];
static u32 framebuffer_permissions;
static u32 framebuffer_size;
static u32 queried, clears, redraws, flushes;
static unsigned last_width;
static char text[11];

u32 *getThreadCommandBuffer(void) { return &tls_commands[current_thread]; }

Result svcQueryMemory(MemInfo *mem, PageInfo *page, u32 start)
{
    (void)page;
    assert(start == fb + 720 * 56 + 3 * (240 - 35));
    *mem = (MemInfo){fb, framebuffer_size, framebuffer_permissions};
    queried = start;
    return 0;
}

void ovDrawRect(u32 addr, u32 stride, u32 format, int y, int x, int h, int width, u32 r, u32 g, u32 b)
{
    assert(addr == fb && stride == 720 && format == 1);
    assert(x == 56 && y == 28 && h == 8 && width <= 80 && r == 0 && g == 0 && b == 0);
    last_width = (unsigned)width;
    ++clears;
}

void ovDrawString(u32 addr, u32 stride, u32 format, u32 width, int y, int x, u32 r, u32 g, u32 b, u8 *s)
{
    assert(addr == fb && stride == 720 && format == 1 && width == 400);
    assert(x == 56 && y == 28 && r == 255 && g == 255 && b == 255);
    assert(strlen((const char *)s) < sizeof(text));
    strcpy(text, (const char *)s);
    ++redraws;
}

Result svcFlushProcessDataCache(Handle proc, u32 start, u32 size)
{
    assert(proc == CUR_PROCESS_HANDLE && start == queried);
    assert(start + size == fb + 720 * (56 + last_width - 1) + 3 * (240 - 28 + 1));
    ++flushes;
    return 0;
}

static void test_seed_frame_refresh_validates_the_retained_draw(void)
{
    framebuffer_permissions = MEMPERM_READ | MEMPERM_WRITE;
    framebuffer_size = 720 * SCREEN_WIDTH;
    y_seed_frame_begin_update(998);
    y_seed_frame_save((u8 *)(uintptr_t)fb, 720, 1, "计时帧 998", 0xffffff);

    // Either a skipped render or a step may leave the last overlaid surface on screen.
    y_seed_frame_begin_update(1000);
    y_seed_frame_refresh(1000);
    assert(redraws == 1 && clears == redraws && flushes == redraws);
    assert(strcmp(text, "1000") == 0 && last_width == 32);

    current_thread = 1;
    y_seed_frame_save((u8 *)(uintptr_t)(fb + 0x10000), 720, 1, "计时帧 42", 0xffffff);
    y_seed_frame_refresh(1001);
    assert(redraws == 1);
    current_thread = 0;
    y_seed_frame_refresh(1001);
    assert(redraws == 2 && strcmp(text, "1001") == 0);

    y_seed_frame_begin_update(1004);
    y_seed_frame_refresh(1004);
    assert(redraws == 2);
    y_seed_frame_save((u8 *)(uintptr_t)fb, 721, 1, "计时帧 1004", 0xffffff);
    y_seed_frame_refresh(1005);
    assert(redraws == 2);

    y_seed_frame_save((u8 *)(uintptr_t)fb, 720, 1, "计时帧 1006", 0xffffff);
    framebuffer_size = queried - fb + 1;
    y_seed_frame_refresh(1007);
    assert(redraws == 2 && clears == redraws && flushes == redraws);
    framebuffer_size = 720 * SCREEN_WIDTH;
    y_seed_frame_refresh(1008); // A failed validation discarded this address.
    assert(redraws == 2);

    y_seed_frame_save((u8 *)(uintptr_t)fb, 720, 1, "计时帧 1008", 0xffffff);
    y_seed_frame_discard();
    y_seed_frame_refresh(1009);
    assert(redraws == 2);
}

int main(void)
{
    test_single_update_and_confirm_once_per_a_hold();
    test_paused_down_and_a_also_reach_the_menu();
    test_mode_switch_only_while_running();
    test_other_titles_still_step_at_the_bottom_screen();
    test_seed_frame_refresh_validates_the_retained_draw();
}
