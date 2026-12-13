#include <assert.h>
#include <stdint.h>
#include <string.h>
#include "ov.h"

static char line[OV_LINE_BYTES];

static void check(const char *text, u32 bytes, u32 limit, u32 width, const char *expected)
{
    memset(line, 0xff, sizeof(line));
    assert(ovCopyLine(line, text, bytes, limit) == width);
    assert(strcmp(line, expected) == 0);
}

static void compact_layout(void)
{
    u32 rows[OV_MAX_LINES];
    char lines[OV_MAX_LINES][OV_LINE_BYTES] = {0};
    for (u32 i = 0; i < OV_MAX_LINES; ++i) strcpy(lines[i], "字");
    assert(ovLayoutRows(rows, lines, 0) == 0);
    for (u32 n = 1; n <= OV_MAX_LINES; ++n) {
        u32 bottom = ovLayoutRows(rows, lines, n);
        assert(bottom <= SCREEN_HEIGHT && bottom >= rows[n-1] + 10);
        assert(rows[0] == OV_FIRST_ROW);
        if (n >= 2) assert(rows[1] == OV_SECOND_ROW);
        for (u32 i = 1; i < n; ++i) assert(rows[i] - rows[i-1] >= 12);
    }
    u32 full = ovLayoutRows(rows, lines, 13);
    assert(full == 196);
    lines[2][0] = 0;
    assert(ovLayoutRows(rows, lines, 13) == full - 9);
    assert(rows[1] == OV_SECOND_ROW);
}

static void clipped_and_invalid_input(void)
{
    check("计时帧 395", 13, 68, 68, "计时帧 395");
    check("计时帧 395", 13, 67, 60, "计时帧 39");
    check("↑↓←→", 12, 48, 48, "↑↓←→");
    check("幻之地点", 12, 48, 48, "幻之地点");
    check("异国", 6, 24, 24, "异国");
    check("seed确认帧 395", 17, 100, 100, "seed确认帧 395");
    check("MT 帧", 6, 35, 24, "MT ");
    check("计时帧", 9, 23, 12, "计");
    check("计时帧", 9, 0, 0, "");
    check("A\xe8\xae", 3, 40, 16, "A?");
    check("\xc0\xaf", 2, 40, 16, "??");
    check("\xed\xa0\x80", 3, 40, 8, "?");
    check("\xf0\x9f\x8e\xae" "A", 5, 40, 16, "?A");
    check("\xe6\x97\xb6X", 3, 40, 12, "时");
    char repeated[301] = {0};
    for (unsigned i = 0; i < 100; i++) memcpy(repeated + i * 3, "时", 3);
    assert(ovCopyLine(line, repeated, 300, OV_MAX_WIDTH) == 372);
    assert(strlen(line) == 93);
    assert(ovCopyLine(line, repeated, 300, 2000) == 384);
    assert(strlen(line) == 96);
}

#ifdef __linux__
// Link this test with -no-pie so the emulated 32-bit framebuffer is addressable.
static u8 pixels[SCREEN_WIDTH * SCREEN_HEIGHT * 3 + 32];
static void test_split_colors(u32 fmt, u32 stride)
{
    // Compare the composite row with two independently positioned strings.
    static u8 expected[sizeof(pixels)];
    char text[] = "野生宝可梦[1]  杖尾鳞甲龙";
    const u32 split = strlen("野生宝可梦");
    const u32 addr = (u32)(uintptr_t)pixels;
    memset(pixels, 0, sizeof(pixels));
    ovDrawString(addr, stride, fmt, SCREEN_WIDTH, OV_SECOND_ROW, OV_LEFT,
                 155, 223, 255, (u8 *)"野生宝可梦");
    memcpy(expected, pixels, sizeof(pixels));
    // Neither a truncated UTF-8 prefix nor an out-of-bounds offset may split a row.
    char title[] = "野生宝可梦";
    const u32 invalid[] = {0, split - 1, split, UINT32_MAX};
    for (unsigned i = 0; i < sizeof(invalid) / sizeof(*invalid); ++i) {
        memset(pixels, 0, sizeof(pixels));
        ovDrawLine(addr, stride, fmt, OV_SECOND_ROW, title, 0x9bdfff, (OvSuffix){invalid[i], 0xffd787});
        assert(!memcmp(pixels, expected, sizeof(pixels)));
    }
    ovDrawString(addr, stride, fmt, SCREEN_WIDTH, OV_SECOND_ROW, OV_LEFT + 5 * 12,
                 255, 215, 135, (u8 *)"[1]  杖尾鳞甲龙");
    memcpy(expected, pixels, sizeof(pixels));
    memset(pixels, 0, sizeof(pixels));
    ovDrawLine(addr, stride, fmt, OV_SECOND_ROW, text, 0x9bdfff, (OvSuffix){split, 0xffd787});
    assert(!memcmp(pixels, expected, sizeof(pixels)));
    assert(strcmp(text, "野生宝可梦[1]  杖尾鳞甲龙") == 0);
}

static void test_pixels(void)
{
    assert((uintptr_t)pixels <= UINT32_MAX);
    for (u32 fmt = 1; fmt <= 3; fmt++) {
        const u32 stride = fmt == 1 ? 720 : 480;
        test_split_colors(fmt, stride);
        const u32 end = stride * SCREEN_WIDTH;
        memset(pixels, 0, sizeof(pixels));
        ovDrawString((u32)(uintptr_t)pixels, stride, fmt, 400, 226, 388,
                     255, 255, 255, (u8 *)"帧1");
        unsigned written = 0;
        for (u32 i = 0; i < sizeof(pixels); i++) {
            if (!pixels[i]) continue;
            assert(i >= 388 * stride && i < end);
            ++written;
        }
        assert(written > 30);

        const char *date = "启动时间 2000-01-10 12:25:40";
        const u32 start = strlen("启动时间 2000-01-10 12:25:");
        // Four full-width characters, then the space and date up to seconds.
        const u32 x = OV_LEFT + 12 * 4 + 8 * strlen(" 2000-01-10 12:25:");
        memset(pixels, 0, sizeof(pixels));
        ovHighlightDigits((u32)(uintptr_t)pixels, stride, fmt, 28, date, start, 3);
        ovHighlightDigits((u32)(uintptr_t)pixels, stride, fmt, 28, date, start - 1, 2);
        for (u32 i = 0; i < sizeof(pixels); ++i) assert(!pixels[i]);
        ovHighlightDigits((u32)(uintptr_t)pixels, stride, fmt, 28, date, start, 2);
        written = 0;
        for (u32 i = 0; i < sizeof(pixels); ++i) {
            if (!pixels[i]) continue;
            assert(i >= (x - 1) * stride && i < (x + 17) * stride);
            ++written;
        }
        assert(written > 100);
    }
}
#endif

int main(void)
{
    compact_layout();
    clipped_and_invalid_input();
#ifdef __linux__
    test_pixels();
#endif
}
