#include "pause_controls.h"
#include "hid.h"
#include "y_seed_frame.h"
#include <stdatomic.h>
#include <stdint.h>

extern u32 y_step_seed_timer(void);

enum PauseFamily { STANDARD, CRYSTAL, GEN6 };
enum PauseAction { WAIT, STEP, RESUME };

static enum PauseFamily family;
static atomic_uint paused;
static atomic_uint shoulders;
static atomic_uint z_unavailable;
// A resumes the game even if the next top-screen sample misses the press.
static atomic_uint pending_a;
static bool y_logic_enabled;
static atomic_uint y_waiting;
static u32 y_previous_held;
static bool y_confirmation_used;
static atomic_uint y_last_a_frame;

void init_pause_controls(u64 title_id)
{
    switch (title_id) {
    case 0x0004000000055D00ULL: // X
    case 0x0004000000055E00ULL: // Y
    case 0x000400000011C400ULL: // Omega Ruby
    case 0x000400000011C500ULL: // Alpha Sapphire
        family = GEN6;
        break;
    default:
        family = ((title_id & 0xfff000) == 0x172000 || (title_id & 0xfff000) == 0x173000)
            ? CRYSTAL : STANDARD;
        break;
    }
    atomic_store(&paused, false);
    atomic_store(&shoulders, false);
    atomic_store(&pending_a, false);
    atomic_store(&z_unavailable, false);
    y_logic_enabled = false;
    atomic_store(&y_waiting, false);
    y_previous_held = 0;
    y_confirmation_used = false;
    atomic_store(&y_last_a_frame, UINT32_MAX);
}

void enable_y_logic_pause(void) { y_logic_enabled = true; }

bool y_logic_shoulder_mode(void) { return y_logic_enabled && atomic_load(&shoulders); }

// Queried by the overlay after the top-screen input sample.
int host_g6_pause_mode(void) { return family == GEN6 ? (int)atomic_load(&shoulders) : -1; }
bool host_g6_z_unavailable(void) { return atomic_load(&z_unavailable); }

static bool chord_pressed(u32 held, u32 pressed, u32 chord)
{
    return held == chord && (pressed & chord) != 0;
}

static bool switch_pause_mode(u32 held, u32 pressed)
{
    if (family != GEN6 || atomic_load(&paused) || !chord_pressed(held, pressed, KEY_DDOWN | KEY_Y))
        return false;
    bool enable = !atomic_load(&shoulders);
    if (enable && !enable_z_buttons()) {
        atomic_store(&z_unavailable, true);
        return false;
    }
    atomic_store(&z_unavailable, false);
    atomic_store(&shoulders, enable);
    return true;
}

static enum PauseAction pause_action(u32 held, u32 pressed, bool shoulder_mode)
{
    if (shoulder_mode) {
        // Releasing one side of the pause chord is not a new shoulder press.
        const u32 z = held & (KEY_ZL | KEY_ZR);
        if (z == KEY_ZR && (pressed & KEY_ZR)) return STEP;
        if (z == KEY_ZL && (pressed & KEY_ZL)) return RESUME;
        if (held == KEY_A && (pressed & KEY_A)) {
            atomic_store(&pending_a, true);
            return RESUME;
        }
    } else {
        if (pressed & (KEY_SELECT | KEY_L)) return STEP;
        if (pressed & (KEY_A | KEY_START | KEY_R)) return RESUME;
    }
    return WAIT;
}

void sample_pause_controls(void)
{
    if (family == GEN6) {
        const bool waiting = atomic_load(&y_waiting);
        if (atomic_exchange(&pending_a, false)) {
            set_menu_press(KEY_A);
            return;
        }
        // A concurrent render must not act on the same key before the loop.
        if (waiting && y_logic_shoulder_mode() && get_current_keys() == KEY_A)
            set_menu_press(0);
    }
    if (y_logic_shoulder_mode()) return;
    u32 held = get_current_keys();
    u32 pressed = held & ~get_previous_keys();
    if (!y_logic_enabled && switch_pause_mode(held, pressed)) return;
    u32 chord = atomic_load(&shoulders) ? KEY_ZL | KEY_ZR : KEY_START | KEY_SELECT;
    if (chord_pressed(held, pressed, chord) ||
        (family == CRYSTAL && chord_pressed(held, pressed, KEY_L | KEY_R)))
        atomic_store(&paused, true);
}

void wait_if_paused(void)
{
    while (atomic_load(&paused)) {
        if (y_logic_enabled && (y_logic_shoulder_mode() || atomic_load(&y_waiting))) return;
        scan_input();
        u32 held = get_current_keys();
        u32 pressed = held & ~get_previous_keys();

        enum PauseAction action = pause_action(held, pressed, atomic_load(&shoulders));
        if (action != WAIT) {
            if (action == RESUME) atomic_store(&paused, false);
            return;
        }
        svcSleepThread(family == GEN6 ? 8000000 : 50000000);
    }
}

static u32 sample_y_input(u32 frame, u32 *pressed)
{
    // The overlay scans this same HID source separately. Its samples must not
    // change which shoulder presses the logic loop has already consumed.
    const u32 held = get_live_keys();
    *pressed = held & ~y_previous_held;
    y_previous_held = held;
    if (*pressed & KEY_A) atomic_store(&y_last_a_frame, frame);
    if (!(held & KEY_A)) y_confirmation_used = false;
    return held;
}

u32 y_take_last_a_frame(void) { return atomic_exchange(&y_last_a_frame, UINT32_MAX); }

bool y_before_update(u32 frame, bool timer_only)
{
    if (!y_logic_enabled) return false;
    y_seed_frame_begin_update(frame);

    u32 pressed;
    u32 held = sample_y_input(frame, &pressed);
    if (switch_pause_mode(held, pressed)) y_seed_frame_discard();

    if (y_logic_shoulder_mode() && chord_pressed(held, pressed, KEY_ZL | KEY_ZR))
        atomic_store(&paused, true);
    if (!y_logic_shoulder_mode()) {
        y_seed_frame_discard();
        return false;
    }
    if (!atomic_load(&paused)) return false;

    atomic_store(&y_waiting, true);
    if (timer_only) y_seed_frame_diag_start(frame);
    for (;;) {
        // A render worker may publish a buffer after the update thread pauses.
        y_seed_frame_refresh(frame);
        const enum PauseAction action = pause_action(held, pressed, true);
        if (timer_only && action == STEP && !(held & KEY_A)) {
            // At the title, select the next synthetic clock frame without
            // releasing the game's logic update. Refresh the timer immediately.
            frame = y_step_seed_timer();
            y_seed_frame_diag_step(frame);
            y_seed_frame_refresh(frame);
        } else if (action != WAIT) {
            const bool confirmation = (held & KEY_A) && !y_confirmation_used;
            if (confirmation) y_confirmation_used = true;
            if (timer_only) y_seed_frame_diag_end();
            if (action == RESUME) {
                atomic_store(&paused, false);
                y_seed_frame_discard();
            }
            atomic_store(&y_waiting, false);
            return confirmation;
        }
        svcSleepThread(8000000);
        held = sample_y_input(frame, &pressed);
    }
}
