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
static const u32 pause_chord = KEY_ZL | KEY_ZR;
static const u32 *samples;
static size_t samples_left;
static u32 overlay_keys, previous_overlay_keys;
static u32 completed;
static u32 manual_timer;
static unsigned manual_steps;
u32 y_step_seed_timer(void) { ++manual_steps; return ++manual_timer; }
static bool z_available = true;
static unsigned z_requests;
bool enable_z_buttons(void)
{
    ++z_requests;
    return z_available;
}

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
    const bool confirmation = y_before_update(completed, false);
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

    // Holding ZL+ZR or releasing ZL while holding ZR must leave the game paused.
    INPUT(pause_chord, pause_chord, KEY_ZR, 0, KEY_A | KEY_ZR);
    assert(update());
    assert(completed == 394);
    wait_if_paused(); // No lower-screen wait may swallow the step.

    // The next gameplay callback must wait for a fresh ZR transition.
    INPUT(KEY_A | KEY_ZR, KEY_A | KEY_ZR, KEY_A, KEY_A | KEY_ZR);
    assert(!update());
    assert(completed == 395);
    wait_if_paused();

    // A ZL press can resume, but the same A hold has already confirmed.
    INPUT(KEY_A | KEY_ZR, KEY_A | KEY_ZR, KEY_A, KEY_A | KEY_ZL);
    assert(!update());
    assert(completed == 396);
    INPUT(KEY_A | KEY_ZL);
    assert(!update());

    // With a fresh A hold, pressing ZL while paused signals confirmation.
    INPUT(pause_chord, 0, KEY_A | KEY_ZL);
    assert(update());
    INPUT(KEY_A | KEY_ZL);
    assert(!update());
}

static void test_zr_steps_and_only_a_replays_to_the_menu(void)
{
    init_pause_controls(pokemon_y);
    enable_y_logic_pause();
    completed = 393;
    INPUT(mode_chord);
    assert(!update());
    // The old chord, arrows and individual L/R presses must leave the bag alone.
    INPUT(KEY_L | KEY_R);
    assert(!update());
    INPUT(pause_chord, KEY_ZR, 0, KEY_DUP, 0, mode_chord, KEY_DDOWN, 0,
          KEY_DDOWN, 0, KEY_R, 0, KEY_L, 0, KEY_ZR);
    assert(!update() && completed == 396);
    assert(menu_edge(0) == 0);
    INPUT(KEY_ZR, KEY_ZR, 0, KEY_ZR);
    assert(!update() && completed == 397);
    INPUT(KEY_ZR, 0, KEY_A);
    assert(update() && completed == 398);
    assert(menu_edge(0) == KEY_A);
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
    INPUT(pause_chord, 0, mode_chord, 0, KEY_ZR);
    assert(!update() && host_g6_pause_mode() == 1);
    // Even at the next step boundary the mode remains locked.
    INPUT(mode_chord, KEY_DDOWN, 0, KEY_ZL);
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
    assert(!y_before_update(0, false)); // Y-only gate has not been enabled.

    overlay_keys = pause_chord;
    previous_overlay_keys = 0;
    sample_pause_controls();
    INPUT(pause_chord, KEY_ZR, 0, KEY_ZR);
    wait_if_paused();
    assert(samples_left == 0);
    INPUT(KEY_ZR, 0, mode_chord, 0, KEY_DUP, 0, KEY_DDOWN, 0, KEY_ZR);
    wait_if_paused();
    assert(samples_left == 0);
    assert(menu_edge(0) == 0);
    INPUT(KEY_DDOWN, 0, KEY_A);
    wait_if_paused();
    assert(samples_left == 0);
    assert(menu_edge(KEY_A) == KEY_A);
    assert(menu_edge(KEY_A) == 0);
    wait_if_paused();

    assert(menu_edge(pause_chord) == pause_chord);
    INPUT(pause_chord, 0, KEY_ZL);
    wait_if_paused();
    assert(samples_left == 0);
    wait_if_paused();
}

static void test_unavailable_buttons_and_non_g6(void)
{
    init_pause_controls(pokemon_x);
    enable_y_logic_pause();
    z_available = false;
    unsigned before = z_requests;
    INPUT(mode_chord);
    assert(!update() && host_g6_pause_mode() == 0 && host_g6_z_unavailable());
    INPUT(mode_chord);
    assert(!update() && z_requests == before + 1);
    assert(menu_edge(0) == 0);
    menu_edge(KEY_START | KEY_SELECT);
    INPUT(0, KEY_SELECT);
    wait_if_paused();
    INPUT(0, KEY_A);
    wait_if_paused();
    assert(samples_left == 0);
    z_available = true;
    INPUT(0);
    assert(!update());
    INPUT(mode_chord);
    assert(!update() && host_g6_pause_mode() == 1 && !host_g6_z_unavailable());
    assert(z_requests == before + 2);
    init_pause_controls(0x00040000001B5000ULL);
    menu_edge(0);
    menu_edge(mode_chord);
    menu_edge(pause_chord);
    wait_if_paused();
    assert(z_requests == before + 2 && host_g6_pause_mode() == -1);
}

static const u32 fb = 0x18100000;
static const u32 fb2 = 0x18200000;
static u32 active_fb;
static bool physical_translation_enabled;
static u32 physical_offset;
u32 svcConvertVAToPA(const void *va, bool writeCheck)
{
    assert(writeCheck);
    const uintptr_t addr = (uintptr_t)va;
    if (!physical_translation_enabled) return 0;
    if ((addr >= fb && addr < fb + 720 * SCREEN_WIDTH) ||
        (addr >= fb2 && addr < fb2 + 720 * SCREEN_WIDTH))
        return (u32)addr + physical_offset;
    return 0;
}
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
    const u32 offset = 720 * 56 + 3 * (240 - 35);
    assert(start == fb + offset || start == fb2 + offset);
    active_fb = start - offset;
    *mem = (MemInfo){active_fb, framebuffer_size, framebuffer_permissions};
    queried = start;
    return 0;
}

void ovDrawRect(u32 addr, u32 stride, u32 format, int y, int x, int h, int width, u32 r, u32 g, u32 b)
{
    assert(addr == active_fb && stride == 720 && format == 1);
    assert(x == 56 && y == 28 && h == 8 && width <= 80 && r == 0 && g == 0 && b == 0);
    last_width = (unsigned)width;
    ++clears;
}

void ovDrawString(u32 addr, u32 stride, u32 format, u32 width, int y, int x, u32 r, u32 g, u32 b, u8 *s)
{
    assert(addr == active_fb && stride == 720 && format == 1 && width == 400);
    assert(x == 56 && y == 28 && r == 255 && g == 255 && b == 255);
    assert(strlen((const char *)s) < sizeof(text));
    strcpy(text, (const char *)s);
    ++redraws;
}

Result svcFlushProcessDataCache(Handle proc, u32 start, u32 size)
{
    assert(proc == CUR_PROCESS_HANDLE && start == queried);
    assert(start + size == active_fb + 720 * (56 + last_width - 1) + 3 * (240 - 28 + 1));
    ++flushes;
    return 0;
}

static void publish_timer(u8 *framebuffer, u32 stride, u32 format, const char *line, u32 color)
{
    y_seed_frame_draw_begin();
    y_seed_frame_save(framebuffer, stride, format, line, color);
    y_seed_frame_draw_end();
}

static void test_seed_frame_refresh_validates_the_retained_draw(void)
{
    framebuffer_permissions = MEMPERM_READ | MEMPERM_WRITE;
    framebuffer_size = 720 * SCREEN_WIDTH;
    y_seed_frame_begin_update(998);
    publish_timer((u8 *)(uintptr_t)fb, 720, 1, "计时帧 998", 0xffffff);

    // Either a skipped render or a step may leave the last overlaid surface on screen.
    y_seed_frame_begin_update(1000);
    y_seed_frame_refresh(1000);
    assert(redraws == 1 && clears == redraws && flushes == redraws);
    assert(strcmp(text, "1000") == 0 && last_width == 32);

    current_thread = 1;
    publish_timer((u8 *)(uintptr_t)fb2, 720, 1, "计时帧 1000", 0xffffff);
    y_seed_frame_refresh(1001);
    assert(redraws == 3 && strcmp(text, "1001") == 0);
    current_thread = 0;
    y_seed_frame_refresh(1001);
    assert(redraws == 3);

    y_seed_frame_begin_update(1004);
    y_seed_frame_refresh(1004);
    assert(redraws == 3);
    publish_timer((u8 *)(uintptr_t)fb, 721, 1, "计时帧 1004", 0xffffff);
    y_seed_frame_refresh(1005);
    assert(redraws == 3);

    publish_timer((u8 *)(uintptr_t)fb, 720, 1, "计时帧 1006", 0xffffff);
    framebuffer_size = queried - active_fb + 1;
    y_seed_frame_refresh(1007);
    assert(redraws == 3 && clears == redraws && flushes == redraws);
    framebuffer_size = 720 * SCREEN_WIDTH;
    y_seed_frame_refresh(1008); // A failed validation discarded this address.
    assert(redraws == 3);

    publish_timer((u8 *)(uintptr_t)fb, 720, 1, "计时帧 1008", 0xffffff);
    y_seed_frame_discard();
    y_seed_frame_refresh(1009);
    assert(redraws == 3);
}

static void test_two_top_buffers_get_each_single_step(void)
{
    const unsigned before = redraws;
    y_seed_frame_discard();
    y_seed_frame_begin_update(770);
    // Both buffers are presented by a different thread from the game update.
    current_thread = 1;
    publish_timer((u8 *)(uintptr_t)fb, 720, 1, "计时帧 770", 0xffffff);
    publish_timer((u8 *)(uintptr_t)fb2, 720, 1, "计时帧 770", 0xffffff);
    current_thread = 0;

    y_seed_frame_begin_update(771);
    y_seed_frame_refresh(771);
    assert(redraws == before + 2 && strcmp(text, "771") == 0);
    y_seed_frame_begin_update(772);
    y_seed_frame_refresh(772);
    assert(redraws == before + 4 && strcmp(text, "772") == 0);
    // No more drawing a retained surface when the timer row disappears.
    publish_timer((u8 *)(uintptr_t)fb, 720, 1, NULL, 0xffffff);
    y_seed_frame_refresh(773);
    assert(redraws == before + 4);
}

static void test_a_edge_records_its_own_frame_without_changing_confirmation(void)
{
    init_pause_controls(pokemon_x);
    enable_y_logic_pause();
    completed = 535;
    INPUT(KEY_A);
    assert(!update());
    assert(y_take_last_a_frame() == 535);
    INPUT(KEY_A);
    assert(!update());
    assert(y_take_last_a_frame() == UINT32_MAX);
}

static void test_title_timer_steps_do_not_release_game_loop(void)
{
    init_pause_controls(pokemon_y);
    enable_y_logic_pause();
    completed = 534;
    INPUT(mode_chord);
    assert(!update());
    manual_timer = completed; // 535
    manual_steps = 0;
    INPUT(pause_chord, 0, KEY_ZR, KEY_ZR, 0, KEY_ZR, 0, KEY_A);
    assert(y_before_update(completed, true));
    assert(samples_left == 0);
    assert(completed == 535); // Still the same game update until A resumes.
    assert(manual_steps == 2 && manual_timer == 537);
    assert(y_take_last_a_frame() == 537);
    u32 diag[15];
    y_seed_frame_diag_read(diag);
    assert(diag[0] == 1 && diag[1] == 535 && diag[2] == 2 && diag[3] == 537);
}

static void test_title_timer_diagnostic_reports_buffer_refresh(void)
{
    u32 diag[15];
    y_seed_frame_discard();
    framebuffer_permissions = MEMPERM_READ | MEMPERM_WRITE;
    framebuffer_size = 720 * SCREEN_WIDTH;
    y_seed_frame_begin_update(422);
    publish_timer((u8 *)(uintptr_t)fb, 720, 1, "计时帧 421", 0xffffff);
    y_seed_frame_diag_start(422);
    y_seed_frame_refresh(422);
    y_seed_frame_diag_step(423);
    y_seed_frame_refresh(423);
    y_seed_frame_diag_end();
    y_seed_frame_diag_read(diag);
    assert(diag[1] == 422 && diag[2] == 1 && diag[3] == 423);
    assert(diag[4] == 1 && diag[5] == 421 && diag[6] == 0);
    assert(diag[9] == 2 && diag[10] == 0 && diag[11] == 0);
    y_seed_frame_discard();
}

static void test_vram_fallback_validates_the_captured_mapping(void)
{
    u32 diag[15];
    y_seed_frame_discard();
    physical_translation_enabled = true;
    physical_offset = 0;
    // The mapping query reports a reserved/read-only region even though
    // the recently presented VRAM buffer translates with write checking.
    framebuffer_permissions = MEMPERM_READ;
    framebuffer_size = 720 * SCREEN_WIDTH;
    y_seed_frame_begin_update(332);
    publish_timer((u8 *)(uintptr_t)fb, 720, 1, "计时帧 331", 0xffffff);
    y_seed_frame_diag_start(332);
    y_seed_frame_refresh(332);
    y_seed_frame_diag_step(333);
    y_seed_frame_refresh(333);
    y_seed_frame_diag_read(diag);
    assert(diag[9] == 2 && diag[10] == 0 && diag[13] == fb && diag[14] == 2);
    // Even if a new mapping is writable, an identity change must reject it.
    physical_offset = 0x1000;
    y_seed_frame_refresh(334);
    y_seed_frame_diag_end();
    y_seed_frame_diag_read(diag);
    assert(diag[9] == 2 && diag[10] == 1 && diag[14] == 2);
    physical_translation_enabled = false;
    framebuffer_permissions = MEMPERM_READ | MEMPERM_WRITE;
    y_seed_frame_discard();
}

int main(void)
{
    test_single_update_and_confirm_once_per_a_hold();
    test_zr_steps_and_only_a_replays_to_the_menu();
    test_mode_switch_only_while_running();
    test_other_titles_still_step_at_the_bottom_screen();
    test_unavailable_buttons_and_non_g6();
    test_seed_frame_refresh_validates_the_retained_draw();
    test_two_top_buffers_get_each_single_step();
    test_a_edge_records_its_own_frame_without_changing_confirmation();
    test_title_timer_steps_do_not_release_game_loop();
    test_title_timer_diagnostic_reports_buffer_refresh();
    test_vram_fallback_validates_the_captured_mapping();
}
