# G7 时间锁定与 3DSTimeFinder

支持《太阳》《月亮》《究极之日》《究极之月》的内部更新版本 2。菜单沿用英文版。插件按 3DSTimeFinder 档案生成主 SFMT seed，推进数仍由游戏决定。主机时钟、昼夜、孵蛋和 SOS 沿用游戏原有处理。

## 第一次锁定实机读到的参数

1. 退出游戏。备份 SD 卡上生效的原版 `default.3gx`，用本版替换。通常路径为 `/luma/plugins/default.3gx`。
2. 启动游戏，进入 PokeReader 的 `Seed Inputs`。看到 `NATIVE` 后按 **A**，出现 `Pair saved` 即已写入 SD 卡。如果菜单锁住，先按 X+Y 解锁。若已经显示 `3DSTIMEFINDER`，可以继续使用该组值。要换一组，先按下文方法恢复原生初始化。
3. 把 **3DSTimeFinder profile** 下同一行的 **Tick**（8 位十六进制）和 **Offset**（十进制毫秒）填进 3DSTimeFinder 对应游戏的 G7 档案。每款游戏单独保存一组，后续重启会复用。

按 A 会把本次估算的启动时间和这组参数一起保存，自动设置 `Request:true`、`Frozen`、`Reuse:true`，同时替换时间编辑页尚未保存的输入。当前游戏的 seed 保持不变，所以重启前仍能看到 `NATIVE`。此时可直接去搜索，无需先重启。

## 每次搜索后只改启动时间

1. 在 3DSTimeFinder 里使用保存的档案搜索目标 seed。
2. 回到 `Time control (dev)`，用 L/R 选择年月日和时分秒，上下键修改。把 `Start time` 设为结果给出的启动时间，`Millisecond` 保持 `000`。插件会自动加上 Offset。
3. 核对 `Expected seed` 和搜索结果一致，按 **A** 保存。游戏运行时先按住 **L+R**，再按 **START+SELECT** 软重启。这个顺序可避开 PokeReader 的暂停组合。
4. 重启后在 `Seed Inputs` 核对 `3DSTIMEFINDER` 和本次实际使用的参数。去 `RNG` 页核对 `Seed`。标题画面停留时间会影响 `Advances`，G7 本次启动的主 seed 在进入标题时已经生成。

**恢复原生初始化或换一组参数**时，在 `Time control (dev)` 选择 `Enable seed clock`，将 `Request` 改为 `false`，按 A 保存并软重启。若要使用电脑里已有的其他档案，也可以用 L/R 切换到 `Tick`、`Offset`，按 B 选下一位，用上下键改数字，然后启用上面的三项设置并保存。若显示 `Gen7 seed hook unavailable`，游戏会使用原生 seed。

## 原生 seed 和搜索结果的区别

原版 PokeReader 的 `Citra` 页显示 Tick 的低 32 位，并把插件启动时刻向下取整到秒、往前减一秒作为基准。Offset 是原生生成 seed 的时间与这个基准相差的毫秒数。若该差值为负数或超出 32 位范围，插件会提示超出范围并保留原档案。

页面上方的 `Seed ticks` 是本次实际输入的完整 64 位值。[3DSTimeFinder v1.1.0 的算法](https://github.com/Admiral-Fish/3DSTimeFinder/blob/99f4015cebff5ed3edab909c8ae31b039b3f0bcf/Source/Core/RNG/SHA256.cpp#L33-L39) 将高 32 位置零，锁定时插件采用同一规则。若实机原生高位非零，即使启动时间相同，锁定后的 seed 也可能与取样当次不同。请用 `Expected seed` 和工具结果核对。

## 可复现的例子

| 启动时间 | Tick（十六进制） | Offset（毫秒） | 初始 seed |
| --- | --- | ---: | --- |
| 2000-01-10 12:25:40 | 041D9CB9 | 55 | 978C08B2 |
| 2000-01-10 12:25:40 | 0038EAC2 | 55 | 4FBB8D0C |
| 2000-01-10 12:25:40 | 0038EAC2 | 56 | 812EBF15 |

首行采用 3DSTimeFinder v1.1.0 的默认 Profile7 参数。现有档案可以继续使用其自己的 Tick 和 Offset。面板的 `Hash time` 显示已经加上 Offset 的时间。计算以 2000-01-01 为纪元，直接使用输入的日历值。

## 在启动前写入预设

也可以在电脑上把配置保存到 SD 卡 `/3ds/PokeReader/time-lock/<TitleID>.ini`，然后启动游戏。游戏内保存会使用同一份配置。可选的新版 `PokeReader-Time.3dsx` 能编辑日期和开关，并保留已有档案参数。

```ini
schema_version=1
title_id=00040000001B5000
target=2000-01-10T12:25:40.000
initial_mode=frozen
reuse=true
enabled=true
penalty_policy=observe
gen7_seed_ticks=041D9CB9
gen7_seed_offset_ms=55
```

| 游戏 | Title ID |
| --- | --- |
| 太阳 | 0004000000164800 |
| 月亮 | 0004000000175E00 |
| 究极之日 | 00040000001B5000 |
| 究极之月 | 00040000001B5100 |

两项档案参数缺省时采用默认档案。需要精确到毫秒的自定义预设，可以在日期中填入毫秒。要在 3DSTimeFinder 中复现同一个 seed，把这部分毫秒并入工具的 Offset。

计算方式见 [3DSTimeFinder 的时间换算](https://github.com/Admiral-Fish/3DSTimeFinder/blob/99f4015/Source/Core/Util/Utility.cpp#L30-L42)、[档案字段格式](https://github.com/Admiral-Fish/3DSTimeFinder/blob/99f4015/Source/Forms/Gen7/ProfileEditor7.cpp#L31-L41)和 [默认档案参数](https://github.com/Admiral-Fish/3DSTimeFinder/blob/99f4015/Source/Core/Gen7/Profile7.cpp#L21-L24)。
