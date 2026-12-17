#include "hid.h"

vu32 *g_key_addr = 0;
u32 g_current_keys = 0;
u32 g_previous_keys = 0;

void set_key_addr(vu32 *key_addr)
{
  g_key_addr = key_addr;
}

void scan_input()
{
  if (g_key_addr != 0)
  {
    g_previous_keys = g_current_keys;
    g_current_keys = get_live_keys();
  }
}

// Replace only this overlay sample. The game and pause loop read live HID.
void set_menu_press(u32 key)
{
  g_previous_keys = 0;
  g_current_keys = key;
}

u32 get_current_keys()
{
  return g_current_keys;
}

u32 get_previous_keys()
{
  return g_previous_keys;
}

u32 get_live_keys(void)
{
  return g_key_addr ? (*g_key_addr | read_z_buttons()) : 0;
}
