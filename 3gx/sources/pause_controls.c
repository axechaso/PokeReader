#include "pause_controls.h"
#include "hid.h"
#include "y_seed_frame.h"
#include <stdatomic.h>

enum PauseFamily { STANDARD, CRYSTAL, GEN6 };
enum PauseAction { WAIT, STEP, RESUME };

static enum PauseFamily family;
static atomic_uint paused;
static atomic_uint shoulders;
// One pause loop produces presses, and the top-screen hook consumes them.
// A game update does not always present a frame before the next step.
enum { MENU_PRESS_CAPACITY = 8 };
static u32 menu_presses[MENU_PRESS_CAPACITY];
static atomic_uint menu_read, menu_write;
static bool y_logic_enabled;
static atomic_uint y_mode_chord_down;
static atomic_uint y_waiting;
static u32 y_previous_held;
static bool y_confirmation_used;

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
    atomic_store(&menu_read, 0);
    atomic_store(&menu_write, 0);
    y_logic_enabled = false;
    atomic_store(&y_mode_chord_down, false);
    atomic_store(&y_waiting, false);
    y_previous_held = 0;
    y_confirmation_used = false;
}

void enable_y_logic_pause(void) { y_logic_enabled = true; }

bool y_logic_shoulder_mode(void) { return y_logic_enabled && atomic_load(&shoulders); }

// Queried by the overlay after the top-screen input sample.
int host_g6_pause_mode(void) { return family == GEN6 ? (int)atomic_load(&shoulders) : -1; }

static bool chord_pressed(u32 held, u32 pressed, u32 chord)
{
    return held == chord && (pressed & chord) != 0;
}

static bool switch_pause_mode(u32 held, u32 pressed)
{
    if (family != GEN6 || !chord_pressed(held, pressed, KEY_DDOWN | KEY_Y))
        return false;
    atomic_fetch_xor(&shoulders, 1);
    return true;
}

static bool switch_y_pause_mode(u32 held)
{
    const bool chord_down = held == (KEY_DDOWN | KEY_Y);
    if (atomic_exchange(&y_mode_chord_down, chord_down) || !chord_down) return false;
    atomic_fetch_xor(&shoulders, 1);
    return true;
}

static enum PauseAction pause_action(u32 held, u32 pressed, bool shoulder_mode)
{
    if (shoulder_mode) {
        // Releasing one side of the pause chord is not a new shoulder press.
        const u32 lr = held & (KEY_L | KEY_R);
        if (lr == KEY_R && (pressed & KEY_R)) return STEP;
        if (lr == KEY_L && (pressed & KEY_L)) return RESUME;
        // The pause loop can see both release and re-press between overlay
        // samples. Pass the same single-key edge to the next menu update.
        if ((held == KEY_DUP || held == KEY_A) && (pressed & held)) {
            const unsigned write = atomic_load(&menu_write);
            if (write - atomic_load(&menu_read) < MENU_PRESS_CAPACITY) {
                menu_presses[write % MENU_PRESS_CAPACITY] = held;
                atomic_store(&menu_write, write + 1);
            }
            return held == KEY_DUP ? STEP : RESUME;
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
        const unsigned read = atomic_load(&menu_read);
        if (read != atomic_load(&menu_write)) {
            set_menu_press(menu_presses[read % MENU_PRESS_CAPACITY]);
            atomic_store(&menu_read, read + 1);
            return;
        }
        // A concurrent render must not act on the same key before the loop.
        if (waiting && y_logic_shoulder_mode() && (get_current_keys() == KEY_DUP || get_current_keys() == KEY_A))
            set_menu_press(0);
    }
    if (y_logic_shoulder_mode()) return;
    u32 held = get_current_keys();
    u32 pressed = held & ~get_previous_keys();
    if (!y_logic_enabled && switch_pause_mode(held, pressed)) return;
    u32 chord = atomic_load(&shoulders) ? KEY_L | KEY_R : KEY_START | KEY_SELECT;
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
        if (y_logic_enabled) {
            // Keep the pause requested. The next update is held at its entry point.
            if (switch_y_pause_mode(held) || y_logic_shoulder_mode() || atomic_load(&y_waiting)) return;
        } else if (switch_pause_mode(held, pressed)) {
            svcSleepThread(family == GEN6 ? 8000000 : 50000000);
            continue;
        }

        enum PauseAction action = pause_action(held, pressed, atomic_load(&shoulders));
        if (action != WAIT) {
            if (action == RESUME) atomic_store(&paused, false);
            return;
        }
        svcSleepThread(family == GEN6 ? 8000000 : 50000000);
    }
}

static u32 sample_y_input(u32 *pressed)
{
    // The overlay scans this same HID source separately. Its samples must not
    // change which shoulder presses the logic loop has already consumed.
    const u32 held = get_live_keys();
    *pressed = held & ~y_previous_held;
    y_previous_held = held;
    if (!(held & KEY_A)) y_confirmation_used = false;
    return held;
}

bool y_before_update(u32 frame)
{
    if (!y_logic_enabled) return false;
    y_seed_frame_begin_update(frame);

    u32 pressed;
    u32 held = sample_y_input(&pressed);
    if (switch_y_pause_mode(held)) y_seed_frame_discard();

    if (y_logic_shoulder_mode() && chord_pressed(held, pressed, KEY_L | KEY_R))
        atomic_store(&paused, true);
    if (!y_logic_shoulder_mode()) {
        y_seed_frame_discard();
        return false;
    }
    if (!atomic_load(&paused)) return false;

    atomic_store(&y_waiting, true);
    y_seed_frame_refresh(frame);
    for (;;) {
        const bool shoulder_mode = y_logic_shoulder_mode();
        const enum PauseAction action = pause_action(held, pressed, shoulder_mode);
        if (action != WAIT) {
            const bool confirmation = shoulder_mode && (held & KEY_A) && !y_confirmation_used;
            if (confirmation) y_confirmation_used = true;
            if (action == RESUME) {
                atomic_store(&paused, false);
                y_seed_frame_discard();
            }
            atomic_store(&y_waiting, false);
            return confirmation;
        }
        svcSleepThread(8000000);
        held = sample_y_input(&pressed);
        // Stay at this update boundary when switching to the default keys.
        if (switch_y_pause_mode(held)) y_seed_frame_discard();
    }
}
