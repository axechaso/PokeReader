// Thanks to https://github.com/44670/ntr_overlay_samples/blob/master/fps/source/ov.h
#pragma once

#include <3ds.h>

#define SCREEN_WIDTH 400
#define SCREEN_HEIGHT 240
#define OV_LEFT 12
#define OV_MAX_LINES 18
#define OV_FIRST_ROW 14
#define OV_SECOND_ROW 28
#define OV_MAX_WIDTH (SCREEN_WIDTH - OV_LEFT * 2)
#define OV_LINE_BYTES (OV_MAX_WIDTH / 12 * 3 + 4)

// Set the text baselines and return the bottom edge of the shaded panel.
u32 ovLayoutRows(u32 *rows, const char lines[][OV_LINE_BYTES], u32 count);

// Clip at a complete character, returning the width of the copied text in pixels.
u32 ovCopyLine(char *dest, const char *src, u32 size, u32 max_width);

// One optional color change at a UTF-8 byte boundary. Zero means a single color.
typedef struct { u32 start, color; } OvSuffix;
void ovDrawLine(u32 addr, u32 stride, u32 format, u32 row, char *line, u32 color, OvSuffix suffix);
void ovHighlightDigits(u32 addr, u32 stride, u32 format, u32 row, const char *line, u32 start, u32 count);
void ovDrawTranspartBlackRect(u32 addr, u32 stride, u32 format, int r, int c, int h, int w, u8 level);
void ovDrawPixel(u32 addr, u32 stride, u32 format, int posR, int posC, u32 r, u32 g, u32 b);
void ovDrawRect(u32 addr, u32 stride, u32 format, int posR, int posC, int h, int w, u32 r, u32 g, u32 b);
void ovDrawChar(u32 addr, u32 stride, u32 format, u8 letter, int y, int x, u32 r, u32 g, u32 b);
void ovDrawString(u32 addr, u32 stride, u32 format, u32 scrnWidth, int posR, int posC, u32 r, u32 g, u32 b, u8 *buf);
