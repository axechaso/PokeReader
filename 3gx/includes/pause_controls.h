#pragma once
#include <3ds.h>

void init_pause_controls(u64 title_id);
void sample_pause_controls(void);
void wait_if_paused(void);
void enable_y_logic_pause(void);
bool y_logic_shoulder_mode(void);
bool y_before_update(u32 frame);
