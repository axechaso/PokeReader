// PNP Compatibility file
// PNP uses wasm, so all functions are wasm compatible - hence the weirdness.

#include <3ds.h>
#include <string.h>
#include <stdio.h>
#include "ov.h"
#include "csvc.h"
#include "pnp.h"
#include "common.h"
#include "title_info.h"
#include "hid.h"
#include "pause_controls.h"
#include "y_seed_frame.h"

u64 game_start_ms = 0;

char print_buffer[OV_MAX_LINES][OV_LINE_BYTES];
u32 print_buffer_color[OV_MAX_LINES];
static OvSuffix suffixes[OV_MAX_LINES];
u32 buffer_index = 0;
static u32 panel_width;
static struct { u32 line, start, count; } focus;
static bool line_accepted;

void host_color_suffix(u32 start, u32 color)
{
  if (line_accepted) suffixes[buffer_index - 1] = (OvSuffix){start, color};
}

void host_highlight_digits(u32 start, u32 count)
{
  if (!line_accepted) return;
  focus.line = buffer_index - 1;
  focus.start = start;
  focus.count = count;
}

static void reset_print(void)
{
  buffer_index = 0;
  line_accepted = false;
  panel_width = 0;
  focus.count = 0;
}

static u32 draw_to_screen_impl(u8 *framebuffer, u32 stride, u32 format, bool capture_timer)
{
  const u32 fmt = format & 15;
  if (!framebuffer || fmt < 1 || fmt > 3 || stride < (fmt == 1 ? 720u : 480u)) {
    if (capture_timer) y_seed_frame_save(NULL, 0, 0, NULL, 0);
    reset_print();
    return 0;
  }
  if (buffer_index == 0)
  {
    if (capture_timer) y_seed_frame_save(NULL, 0, 0, NULL, 0);
    return 0;
  }

  // Dim busy backgrounds to one quarter brightness, including the tallest glyph.
  u32 rows[OV_MAX_LINES];
  const u32 panel_bottom = ovLayoutRows(rows, print_buffer, buffer_index);
  ovDrawTranspartBlackRect((u32)framebuffer, stride, format, 8, 6, panel_bottom - 8, panel_width + 12, 2);

  ovDrawRect((u32)framebuffer, stride, format, 8, 6, 1, panel_width + 12, 100, 217, 222);
  for (u32 i = 0; i < buffer_index; i++)
  {
    ovDrawLine((u32)framebuffer, stride, format, rows[i], print_buffer[i], print_buffer_color[i], suffixes[i]);
  }

  if (focus.count && focus.line < buffer_index) {
    ovHighlightDigits((u32)framebuffer, stride, format, rows[focus.line],
                      print_buffer[focus.line], focus.start, focus.count);
  }
  if (capture_timer) {
    const u32 color = suffixes[1].start ? suffixes[1].color : print_buffer_color[1];
    y_seed_frame_save(framebuffer, stride, format, buffer_index >= 2 ? print_buffer[1] : NULL, color);
  }
  const u32 columns = panel_width + 18;
  reset_print();
  return columns;
}

u32 draw_to_screen(u32 screenId, u8 *framebuffer, u32 stride, u32 format)
{
  const bool capture_timer = screenId == 0 && y_logic_shoulder_mode();
  if (capture_timer) y_seed_frame_draw_begin();
  const u32 columns = draw_to_screen_impl(framebuffer, stride, format, capture_timer);
  if (capture_timer) y_seed_frame_draw_end();
  return columns;
}

void host_print(u32 ptr, u32 size, u32 color)
{
  line_accepted = buffer_index < OV_MAX_LINES;
  if (line_accepted)
  {
    const u32 width = ovCopyLine(print_buffer[buffer_index], (const char *)ptr, size, OV_MAX_WIDTH);
    if (width > panel_width) panel_width = width;
    print_buffer_color[buffer_index] = color;
    suffixes[buffer_index] = (OvSuffix){0};
    buffer_index++;
  }
}

void host_read_mem(u32 game_addr, u32 size, u32 out_ptr)
{
  memcpy((void *)out_ptr, (void *)game_addr, size);
}

void host_write_mem(u32 game_addr, u32 size, u32 in_ptr)
{
  memcpy((void *)game_addr, (void *)in_ptr, size);
}

u32 host_just_pressed()
{
  return (get_previous_keys() ^ 0xffffffff) & get_current_keys();
}

u32 host_is_just_pressed(u32 io_bits)
{
  u32 just_pressed = host_just_pressed();
  bool is_just_pressed = (just_pressed & io_bits) != 0 && io_bits == get_current_keys();
  return (u32)is_just_pressed;
}

void host_set_print_max_len(u32 max_len)
{
  // Compatibility with the ASCII host ABI. This overlay uses physical pixel widths.
  (void)max_len;
}

u64 host_get_game_title_id()
{
  return get_title_id();
}

void set_game_start_ms(u64 ms)
{
  game_start_ms = ms;
}

u64 host_game_start_ms()
{
  return game_start_ms;
}

u32 trampoline_addr = 0;
u32 route_hook_addr = 0;

void set_trampoline_addr(u32 trampoline) {
  trampoline_addr = trampoline;
}

u32 get_trampoline_addr() {
  return trampoline_addr;
}

void set_route_hook_addr(u32 route_hook) {
  route_hook_addr = route_hook;
}

u32 get_route_hook_addr() {
  return route_hook_addr;
}

u32 pa_from_va_ptr(u32 addr) {
  return (u32)PA_FROM_VA_PTR(addr);
}

bool is_citra() {
  s64 out = 0;
  svcGetSystemInfo(&out, 0x20000, 0);
  return out != 0;
}

bool is_memory_mapped(u32 addr) {
  MemInfo info;
  PageInfo page;
  s32 result = svcQueryMemory(&info, &page, addr);
  return result == 0 && info.size > 0 && (info.perm & MEMPERM_READ) != 0;
}
