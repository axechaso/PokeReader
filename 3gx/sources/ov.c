// Thanks to https://github.com/44670/ntr_overlay_samples/blob/master/fps/source/ov.c
#include "font.h"
#include "ov.h"
#include "zh_glyphs.h"
#include <stdint.h>
#include <string.h>

u32 ovLayoutRows(u32 *rows, const char lines[][OV_LINE_BYTES], u32 count)
{
  if (!count || count > OV_MAX_LINES) return 0;
  // The G6 timer updates its digits on the second line while paused.
  rows[0] = OV_FIRST_ROW;
  if (count > 1) rows[1] = OV_SECOND_ROW;
  const u32 pitch = count <= 16 ? 14 : (count == 17 ? 13 : 12);
  for (u32 i = 2; i < count; i++) {
    // Empty lines serve as small gaps between groups.
    rows[i] = rows[i - 1] + (lines[i - 1][0] ? pitch : 5);
  }
  return rows[count - 1] + 14;
}

void ovDrawTranspartBlackRect(u32 addr, u32 stride, u32 format, int r, int c, int h, int w, u8 level)
{
  format &= 0x0f;
  int posC;
  for (posC = c; posC < c + w; posC++)
  {
    if (format == 2)
    {
      u16 *sp = (u16 *)(uintptr_t)(addr + stride * posC + 240 * 2 - 2 * (r + h - 1));
      u16 *spEnd = sp + h;
      while (sp < spEnd)
      {
        u16 pix = *sp;
        u16 r = (pix >> 11) & 0x1f;
        u16 g = (pix >> 5) & 0x3f;
        u16 b = (pix & 0x1f);
        pix = ((r >> level) << 11) | ((g >> level) << 5) | (b >> level);
        *sp = pix;
        sp++;
      }
    }
    else if (format == 3)
    {
      u16 *sp = (u16 *)(uintptr_t)(addr + stride * posC + 240 * 2 - 2 * (r + h - 1));
      u16 *spEnd = sp + h;
      while (sp < spEnd)
      {
        u16 pix = *sp;
        u16 r = (pix >> 11) & 0x1f;
        u16 g = (pix >> 6) & 0x1f;
        u16 b = (pix >> 1) & 0x1f;
        pix = ((r >> level) << 11) | ((g >> level) << 6) | ((b >> level) << 1) | (pix & 1);
        *sp = pix;
        sp++;
      }
    }
    else if (format == 1)
    {
      u8 *sp = (u8 *)(uintptr_t)(addr + stride * posC + 240 * 3 - 3 * (r + h - 1));
      u8 *spEnd = sp + 3 * h;
      while (sp < spEnd)
      {
        sp[0] >>= level;
        sp[1] >>= level;
        sp[2] >>= level;
        sp += 3;
      }
    }
  }
}

void ovDrawPixel(u32 addr, u32 stride, u32 format, int posR, int posC, u32 r, u32 g, u32 b)
{
  format &= 0x0f;
  if (format == 2)
  {
    u16 pix = ((r >> 3) << 11) | ((g >> 2) << 5) | (b >> 3);
    *(u16 *)(uintptr_t)(addr + stride * posC + 480 - 2 * posR) = pix;
  }
  else if (format == 3)
  {
    u16 pix = ((r >> 3) << 11) | ((g >> 3) << 6) | ((b >> 3) << 1) | 1;
    *(u16 *)(uintptr_t)(addr + stride * posC + 480 - 2 * posR) = pix;
  }
  else
  {
    u8 *sp = (u8 *)(uintptr_t)(addr + stride * posC + 720 - 3 * posR);
    sp[0] = b;
    sp[1] = g;
    sp[2] = r;
  }
}

void ovDrawRect(u32 addr, u32 stride, u32 format, int posR, int posC, int h, int w, u32 r, u32 g, u32 b)
{
  int r_, c_;
  for (c_ = posC; c_ < posC + w; c_++)
  {
    for (r_ = posR; r_ < posR + h; r_++)
    {
      ovDrawPixel(addr, stride, format, r_, c_, r, g, b);
    }
  }
}

void ovDrawChar(u32 addr, u32 stride, u32 format, u8 letter, int y, int x, u32 r, u32 g, u32 b)
{

  int i;
  int k;
  int c;
  unsigned char mask;
  unsigned char l;

  if ((letter < 32) || (letter > 126))
  {
    letter = '?';
  }

  c = (letter - 32) * 8;

  for (i = 0; i < 8; i++)
  {
    mask = 0b10000000;
    l = font[i + c];
    for (k = 0; k < 8; k++)
    {
      if ((mask >> k) & l)
      {
        ovDrawPixel(addr, stride, format, i + y, k + x, r, g, b);
      }
    }
  }
}

// The frame buffer contains only complete UTF-8 sequences after ovCopyLine.
// Unsupported or malformed input becomes one visible ASCII question mark.
static u32 decode(const u8 *s, u32 left, u32 *code)
{
  *code = '?';
  if (*s < 0x80)
  {
    if (*s >= 32 && *s <= 126) *code = *s;
    return 1;
  }
  if (*s < 0xc2 || *s > 0xf4) return 1;
  u32 count = *s < 0xe0 ? 2 : *s < 0xf0 ? 3 : 4;
  if (left < count) return left;
  u32 value = *s & (0x7f >> count);
  for (u32 i = 1; i < count; i++) {
    if ((s[i] & 0xc0) != 0x80) return i;
    value = (value << 6) | (s[i] & 0x3f);
  }
  if (count < 4 && (count == 2 || value >= 0x800) && (value < 0xd800 || value > 0xdfff))
    *code = value;
  return count;
}

static const u16 *bitmap(u32 code)
{
  u32 lo = 0, hi = sizeof(zh_glyphs) / sizeof(zh_glyphs[0]);
  while (lo < hi) {
    u32 mid = (lo + hi) / 2;
    if (zh_glyphs[mid].code == code) return zh_glyphs[mid].rows;
    if (zh_glyphs[mid].code < code) lo = mid + 1;
    else hi = mid;
  }
  return NULL;
}

u32 ovCopyLine(char *dest, const char *src, u32 size, u32 max_width)
{
  u32 written = 0, width = 0;
  for (u32 i = 0; i < size && src[i];) {
    u32 code;
    const u32 bytes = decode((const u8 *)src + i, size - i, &code);
    if (code > 127 && !bitmap(code)) code = '?';
    const u32 advance = code > 127 ? 12 : 8;
    if (width + advance > max_width || written + bytes >= OV_LINE_BYTES) break;
    if (code <= 127) dest[written++] = (char)code;
    else {
      memcpy(dest + written, src + i, bytes);
      written += bytes;
    }
    width += advance;
    i += bytes;
  }
  dest[written] = 0;
  return width;
}

void ovDrawString(u32 addr, u32 stride, u32 format, u32 scrnWidth, int posR, int posC, u32 r, u32 g, u32 b, u8 *buf)
{
  const u32 len = strlen((const char *)buf);
  // The original overlay addresses rows 1..240 and columns 0..399.
  if (posR < 1 || posC < 0 || posR > SCREEN_HEIGHT - 7) return;
  for (u32 i = 0; i < len;) {
    u32 code;
    i += decode(buf + i, len - i, &code);
    const u16 *rows = code > 127 ? bitmap(code) : NULL;
    const u32 advance = rows ? 12 : 8;
    if ((u32)posC + advance > scrnWidth || posC + (int)advance > SCREEN_WIDTH) return;
    if (rows) {
      if (posR < 3 || posR > SCREEN_HEIGHT - 9) return;
      for (int y = 0; y < 12; y++) {
        u16 mask = rows[y];
        while (mask) {
          const int x = __builtin_clz((unsigned)mask) - 16;
          ovDrawPixel(addr, stride, format, posR - 2 + y, posC + x, r, g, b);
          mask ^= 0x8000u >> x;
        }
      }
    } else {
      ovDrawChar(addr, stride, format, code <= 127 ? (u8)code : '?', posR, posC, r, g, b);
    }
    posC += advance;
  }
}

// Split only clipped UTF-8 lines, keeping the original buffer intact for
// paused frame redraws and the date-field highlight.
void ovDrawLine(u32 addr, u32 stride, u32 format, u32 row, char *line, u32 color, OvSuffix suffix)
{
  u32 x = OV_LEFT;
  if (suffix.start && suffix.start < strlen(line) && ((u8)line[suffix.start] & 0xc0) != 0x80) {
    char prefix[OV_LINE_BYTES];
    x += ovCopyLine(prefix, line, suffix.start, OV_MAX_WIDTH);
    ovDrawString(addr, stride, format, SCREEN_WIDTH, row, OV_LEFT, color >> 16 & 255,
                 color >> 8 & 255, color & 255, (u8 *)prefix);
    line += suffix.start;
    color = suffix.color;
  }
  ovDrawString(addr, stride, format, SCREEN_WIDTH, row, x, color >> 16 & 255,
               color >> 8 & 255, color & 255, (u8 *)line);
}

// A selected date field is an ASCII run in a clipped UTF-8 line.
void ovHighlightDigits(u32 addr, u32 stride, u32 format, u32 row, const char *line, u32 start, u32 count)
{
  const u32 length = strlen(line);
  if (!count || start >= length || count > length - start || row < 3 || row > SCREEN_HEIGHT - 9) return;
  for (u32 i = 0; i < count; ++i) {
    if (line[start + i] < '0' || line[start + i] > '9') return;
  }
  char prefix[OV_LINE_BYTES];
  const u32 x = OV_LEFT + ovCopyLine(prefix, line, start, OV_MAX_WIDTH);
  if (count > (SCREEN_WIDTH - OV_LEFT - x) / 8) return;
  ovDrawRect(addr, stride, format, row - 2, x - 1, 12, 8 * count + 2, 255, 215, 135);
  for (u32 i = 0; i < count; ++i)
    ovDrawChar(addr, stride, format, line[start + i], row, x + 8 * i, 8, 18, 26);
}
