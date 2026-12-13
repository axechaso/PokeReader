#include <3ds.h>

void set_key_addr(vu32 *key_addr);
void scan_input();
void set_menu_press(u32 key);
u32 get_current_keys();
u32 get_previous_keys();
u32 get_live_keys(void);
