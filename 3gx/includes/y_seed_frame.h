#pragma once
#include <3ds.h>

void y_seed_frame_begin_update(u32 frame);
// Hold during top-screen overlay drawing and registration so a paused update
// cannot rewrite pixels while the renderer is drawing them.
void y_seed_frame_draw_begin(void);
void y_seed_frame_draw_end(void);
void y_seed_frame_save(u8 *framebuffer, u32 stride, u32 format, const char *line, u32 color);
void y_seed_frame_refresh(u32 frame);
void y_seed_frame_discard(void);
