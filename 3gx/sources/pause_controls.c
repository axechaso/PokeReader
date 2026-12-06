#include "pause_controls.h"
#include "hid.h"
#include "pokereader.h"
#include "time_lock.h"

enum PauseFamily { STANDARD, CRYSTAL, GEN6 };
static enum PauseFamily family;
static bool paused;
static bool shoulders;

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
}

// Queried by the overlay after the top-screen input sample.
int host_g6_pause_mode(void) { return family == GEN6 ? (int)shoulders : -1; }

static bool chord_pressed(u32 held, u32 pressed, u32 chord)
{
    return held == chord && (pressed & chord) != 0;
}

static bool switch_pause_mode(u32 held, u32 pressed)
{
    if (family != GEN6 || !chord_pressed(held, pressed, KEY_DDOWN | KEY_Y))
        return false;
    shoulders = !shoulders;
    return true;
}

void sample_pause_controls(void)
{
    u32 held = get_current_keys();
    u32 pressed = held & ~get_previous_keys();
    if (switch_pause_mode(held, pressed)) return;
    u32 chord = shoulders ? KEY_L | KEY_R : KEY_START | KEY_SELECT;
    if (chord_pressed(held, pressed, chord) ||
        (family == CRYSTAL && chord_pressed(held, pressed, KEY_L | KEY_R)))
        paused = true;
}

void wait_if_paused(void)
{
    if (!paused) return;
    y_seed_clock_pause(true);
    while (paused) {
        scan_input();
        u32 held = get_current_keys();
        u32 pressed = held & ~get_previous_keys();
        if (!switch_pause_mode(held, pressed)) {
            if (shoulders) {
                // Require a fresh single shoulder press. A can accompany R on the
                // confirmation frame, and releasing the pause chord does nothing.
                u32 lr = held & (KEY_L | KEY_R);
                if (lr == KEY_R && (pressed & KEY_R)) break;
                if (lr == KEY_L && (pressed & KEY_L)) paused = false;
            } else {
                if (pressed & (KEY_SELECT | KEY_L)) break;
                if (pressed & (KEY_A | KEY_START | KEY_R)) paused = false;
            }
        }
        if (paused) svcSleepThread(family == GEN6 ? 8000000 : 50000000);
    }
    y_seed_clock_pause(false);
}
