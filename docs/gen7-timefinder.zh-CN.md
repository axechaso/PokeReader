# G7 时间锁定与 3DSTimeFinder

支持《太阳》《月亮》《究极之日》《究极之月》的内部更新版本 2。菜单沿用英文版。插件按 3DSTimeFinder 档案生成主 SFMT seed，推进数仍由游戏决定。主机时钟、昼夜、孵蛋和 SOS 沿用游戏原有处理。

## 第一次锁定 Tick 和 Offset

1. 将英文版 `default.3gx` 放到 SD 卡的 `/luma/plugins/default.3gx`。启动游戏，打开 **Seed RNG**。如果菜单已锁住，按 **X+Y** 解锁菜单输入。
2. 页面显示本次启动时间、Tick 和 Offset。原生启动取得数据后，按 **Y** 保存这组参数。将 Tick（八位十六进制）和 Offset（十进制毫秒）填入 3DSTimeFinder 对应游戏的档案。
3. 查到目标 seed 后，在同一页按 **A** 编辑启动时间。用 **L/R** 选择字段，**↑/↓** 加减一，**X/Y** 减十或加十。按 **A** 保存，按 **B** 取消并留在本页，或按 **←** 放弃修改并返回主菜单。
4. 在游戏中先按住 **L+R**，再按 **START+SELECT** 软重启。进 **RNG** 页对照本次 `Seed` 与搜索结果。标题等待时间会影响 `Advances`。

以后查同一档案，只需修改时间、保存并软重启。要解除锁定，在 **Seed RNG** 浏览状态按 **X**。下次生成 seed 时会使用原生输入。若要换一组 Tick 和 Offset，可在解除后软重启，再按 **Y** 保存新测得的参数。

## 启动时间与 Offset

原版 Citra 页取 Tick 的低 32 位，将启动时刻向下取整到秒并往前减一秒，再从生成 seed 的时刻减去它，得到 Offset。**This launch** 和 **Tick / Offset** 显示本次生成 seed 的输入，**Start time** 是下次使用的目标时间。两者都显示到秒。Offset 保留毫秒精度。

锁定时插件按 3DSTimeFinder 的算法将 Tick 的高 32 位置零。原生 Tick 的高位非零时，第一次锁定后生成的 seed 可能与取样当次不同。可用 **Expected seed** 核对搜索结果。[3DSTimeFinder 的 seed 算法](https://github.com/Admiral-Fish/3DSTimeFinder/blob/99f4015cebff5ed3edab909c8ae31b039b3f0bcf/Source/Core/RNG/SHA256.cpp#L33-L39)

## 可复现的例子

| 启动时间 | Tick（十六进制） | Offset（毫秒） | 初始 seed |
| --- | --- | ---: | --- |
| 2000-01-10 12:25:40 | 041D9CB9 | 55 | 978C08B2 |
| 2000-01-10 12:25:40 | 0038EAC2 | 55 | 4FBB8D0C |
| 2000-01-10 12:25:40 | 0038EAC2 | 56 | 812EBF15 |

首行采用 3DSTimeFinder v1.1.0 的默认 Profile7 参数。现有档案可以继续使用其自己的 Tick 和 Offset。插件在计算 seed 时将 Offset 加到启动时间上。计算以 2000-01-01 为纪元，直接使用输入的日历值。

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

旧文件可继续读取。插件按整秒使用 `target`，亚秒差值由 `gen7_seed_offset_ms` 提供。

计算方式见 [3DSTimeFinder 的时间换算](https://github.com/Admiral-Fish/3DSTimeFinder/blob/99f4015/Source/Core/Util/Utility.cpp#L30-L42)、[档案字段格式](https://github.com/Admiral-Fish/3DSTimeFinder/blob/99f4015/Source/Forms/Gen7/ProfileEditor7.cpp#L31-L41)和 [默认档案参数](https://github.com/Admiral-Fish/3DSTimeFinder/blob/99f4015/Source/Core/Gen7/Profile7.cpp#L21-L24)。
