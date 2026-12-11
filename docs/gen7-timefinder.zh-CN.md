# G7 时间锁定与 3DSTimeFinder

支持《太阳》《月亮》《究极之日》《究极之月》的内部更新版本 2。菜单沿用英文版。插件按 3DSTimeFinder 档案生成主 SFMT seed，推进数仍由游戏决定。主机时钟、昼夜、孵蛋和 SOS 沿用游戏原有处理。

## 用搜索结果命中 seed

1. 退出游戏。备份 SD 卡上生效的原版 `default.3gx`，用本版替换。通常路径为 `/luma/plugins/default.3gx`。
2. 在 3DSTimeFinder 选对应的 G7 游戏档案，找到搜索结果的日期、时间和初始 seed。记下档案的 **Tick**（十六进制）和 **Offset**（十进制毫秒）。
3. 游戏内打开 PokeReader 的 `Time control (dev)`，把 `Start time` 填成结果给出的启动时间。3DSTimeFinder v1.1.0 的结果精确到秒，`Millisecond` 设为 `000`。
4. L/R 切换到 `Tick`、`Offset`。B 选下一位，上下键改数字。位置从最右边的数字开始。核对 **Expected seed** 与搜索结果一致。
5. 设 `Request:true`、`Frozen`、`Reuse:true`，按 A 保存。游戏运行时先按住 L+R，再按 START+SELECT 进行软重启。这个顺序可避开 PokeReader 的 START+SELECT 暂停组合。
6. 新进程的 `Seed Inputs` 显示 `3DSTIMEFINDER` 和实际进入计算的 tick、日期。去 `RNG` 页核对 `Seed`。标题画面停留时间会影响 `Advances`，G7 本次启动的主 seed 在进入标题时已经生成。

G7 的软重启会重新启动游戏进程，因此保持 `Reuse:true`。要恢复原生初始化，在菜单将 `Request` 改为 `false` 并按 A，再软重启。插件按内部更新号和关键指令识别版本。若显示 `Gen7 seed hook unavailable`，游戏会使用原生 seed。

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
