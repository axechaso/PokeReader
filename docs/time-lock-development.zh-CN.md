# PokeReader 时间控制开发版

版本 0.9.0-dev.1。

《X／Y》内部更新 5 和《终极红宝石／始源蓝宝石》内部更新 7 支持给生成 MT seed 的时钟设置启动时间。启用后，插件按游戏主循环的更新次数计算标题等待时间。G7 内部更新 2 支持按启动时间和档案参数复现 3DSTimeFinder 的主 SFMT seed，操作见 [G7 时间锁定说明](gen7-timefinder.zh-CN.md)。日常游戏日历由主机提供。

## 交付内容

| 文件 | 用途 |
| --- | --- |
| `default.3gx` | 整合版 PokeReader：原有乱数功能、Time control (dev) 菜单、诊断导出 |
| `PokeReader-Time.3dsx` | Homebrew Launcher 中运行的独立日期预设编辑器 |
| `PokeReader-Clock-Lab.exe`（Windows 包） | 电脑端交互式时钟实验程序，无需游戏文件 |
| `build-info.txt` | 构建环境、依赖指纹、提交编号和产物 SHA-256 |
| `adapter-status.json` | 全局游戏日历适配清单 |

保留上游 GPL-3.0 许可。源码、测试和构建流程随本仓库提供。

## 安装与操作

1. 将整合版放到 SD 卡 `/luma/plugins/default.3gx`。已有同名插件时先保留副本，再使用本版替换。
2. 将编辑器放到 `/3ds/PokeReader-Time/PokeReader-Time.3dsx`，从 Homebrew Launcher 运行。
3. 编辑器左右键选择游戏，L/R 选择字段，上/下修改，A 保存；B 放弃未保存改动并重新读取，START 退出。非法日期会被拒绝，例如不能把 1 月 31 日直接改成 2 月 31 日。
4. 进入游戏后按 PokeReader 原有操作显示界面：START+上显示/隐藏，X+Y 解锁菜单，方向键选择 `Time control (dev)`，右键进入。

日期预设按游戏存放在 `/3ds/PokeReader/time-lock/<16位TitleID>.ini`。修改这些文件不会更改主机系统时间或用户时间偏移。编辑器也不改写游戏存档。

### 游戏内开发菜单

| 操作 | 行为 |
| --- | --- |
| L/R，上/下 | 选择并编辑下一次完整启动的预设字段 |
| A | 保存预设；保存成功才清除未保存标记 |
| X | 切换**预览**的锁定/运行状态，释放瞬间连续 |
| B | 在预览锁定时按选定步长调整：±1 毫秒、±1 秒或 ±1 分钟 |
| SELECT | 用编辑后的目标重新开始一次预览会话 |
| Y | 导出本次进程的诊断 CSV |
| 左键 | 返回 PokeReader 主菜单 |

编辑下一次启动的目标不会立即改变现有预览。SELECT 才会按新目标重置预览。START+SELECT 仍是原有游戏暂停组合；预览控制不修改游戏 RNG。

在上述四款 G6 游戏中，先为当前游戏选好启动时间，把 `Request` 设为 `true`，选择 `Frozen` 和 `Reuse:true`，按 A 保存。看到 `Seed clock: START TIME + FRAMES` 即已启用。下次软重启可直接使用这份预设。要恢复系统读时，将 `Request` 改为 `false` 并按 A，界面会显示 `Seed clock: ORIGINAL`。X 键和预览里的步长只控制菜单预览。

运行模式预览按平台 tick 前进；休眠覆盖、HOME 恢复和实际游戏时钟语义均未通过实机验收。出现计时倒退或越界会报错，SELECT 可重新开始预览。

## 预设格式与保存恢复

```ini
schema_version=1
title_id=00040000001B5000
target=2026-10-26T12:00:00.000
initial_mode=frozen
reuse=true
enabled=false
penalty_policy=observe
```

日期是本地日历值，不做电脑时区转换。有效范围为 2000–2099；省略毫秒时按 `.000` 读取。字段必须完整，重复、未知字段、错误 Title ID、不兼容 schema 和未知惩罚策略均会被拒绝。`penalty_policy` 本版只接受 `observe`，不修改惩罚状态。

保存顺序为：写 `.tmp` 并刷新 → 回读校验 → 将有效旧预设保留为 `.bak` → 将临时文件改名为 `.ini`。主文件缺失或解析失败时尝试有效备份；不把损坏的主文件覆盖到有效备份。遇到 SD 错误会报告保存失败。文件系统模拟测试覆盖保存各边界中断、部分写入和改名失败；真实 SD 断电行为尚未实测。

## 无需 3DS 的电脑测试

Windows 包中运行 `PokeReader-Clock-Lab.exe --deterministic`。也可安装 Rust 后从源码运行：

```text
cargo +nightly-2024-03-21 run --manifest-path time_lock_core/Cargo.toml --example clock_lab -- --deterministic
```

输入以下命令可以观察锁定、释放和再次锁定的连续性：

```text
read
step 1
release
tick 1500
freeze
step -1
retry
quit
```

默认目标是 `2026-10-26T12:00:00.000`。上述输出依次包含 `.000`、`.001`、`12:00:01.501`、`12:00:01.500`，重试后回到初始目标。`tick` 指绝对模拟 tick，单位为毫秒；减小它会触发倒退错误。省略 `--deterministic` 时使用电脑单调时钟。`target <日期>` 修改下次重试目标，`save <文件路径>` 导出预设。已有预设可用 `--preset <路径> --title <TitleID>` 读取；导出时保留其请求开关。

## 诊断与后续游戏适配

日志位于 `/3ds/PokeReader/time-lock/logs/<TitleID>-<启动tick>.csv`。第一批事件保留在固定 32 条缓冲中，满后增加丢弃计数；热路径不分配内存、不写 SD。导出时先在短互斥区复制快照，再格式化并写盘，避免 ARM 上 64 位字段撕裂。

### Pokémon Y 更新 5 的时间缓存诊断

Y 的 Title ID 是 `0004000000055E00`。更新 5 上，插件观察日历缓存 `0x005D45E0`，数值发生变化时记录 `GameTimeCache`。生成 seed 时实际使用了预设时钟，会记录 `SeedTimeHook`，其中 `game_ms` 是从 2000-01-01 开始的毫秒数，`value` 是此次采用的逻辑帧号，启动时为 0。日志头的 `game_clock=y-seed-frames` 表示 Y 在导出时已启用该模式。X、终极红宝石和始源蓝宝石使用 `gen6-seed-frames`。若 `dropped` 大于零，较晚的确认操作可能已超出缓冲容量。

测试步骤：

1. 构建并安装新的 `default.3gx`，启动 Pokémon Y 更新 5。
2. 冷启动后进入游戏，打开 PokeReader 的 Time control 页面，按 Y 导出诊断 CSV。
3. 完整退出并重新启动，再导出一次；随后分别做一次强制刷新、HOME 返回、休眠恢复和触发一个每日事件，再各导出一次。
4. 对比 CSV 中的 `GameTimeCache` 行：冷启动应先出现一次初始化值，刷新路径只在缓存更新时出现新值；值应按 2000 纪元毫秒递增。当前预览菜单不会改变这些值。

如果没有 `GameTimeCache` 行，先确认运行的是更新 5、Title ID 是 Y，并检查 `0x005D45E0` 是否映射。该日志只能证明缓存读写时序，仍不能证明所有每日事件或惩罚逻辑都只依赖这一处缓存。

### G6 的 seed 与标题等待时间

1. 启用预设后软重启。在标题画面尽快按 A 进入存档选择页，记下 RNG 页的 `Init seed`。
2. 再软重启一次，使用同一存档和启动时间，在同一标题画面多等约 5 秒再进入存档选择页。两次 seed 应有差异。整段测试避免写入游戏存档，因为重新保存可能改变 `Save var`。
3. 在存档选择页按 B 回标题，再按 A 进入存档选择页。要观察的是这次确认后菜单和游戏能否正常响应，以及 MT 在游戏实际消耗随机数时能否继续计数。每次完成 MT 初始化都会重新开始计数，即使两次初始 seed 恰好相同。

四款游戏均在启动初始化时把 `Seed frame` 清零。插件在每次主循环更新前计数（XY 为 `0x00106714`，ORAS 为 `0x00106734`），按 `启动时间 + floor(逻辑帧 × 1000 / 60)` 毫秒给出 seed 读时。按一次 R 放行一次主循环。暂停等待、SD 读写耗时和主机调度都不会单独增加帧号。固定 60 Hz 是当前换算模型，与模拟器的绝对偏移仍需校准。按 B 回标题延续计数，重新走启动初始化路径才清零。冷启动时，若第一次读时早于预设加载，就使用原生时间。首次画面回调会加载 SD 预设，之后再软重启即可从预设时间开始。

### G6 标题画面暂停键

G6 默认仍使用 `START+SELECT` 暂停、`SELECT` 逐帧、`START` 或 `A` 恢复。为了避免 `START` 同时触发进入存档页面，可以按 `Y+下方向键` 切换到肩键模式。肩键模式使用 `L+R` 暂停，`R` 逐帧，`L` 恢复。这个模式只在当前进程生效，重新启动插件后回到 `START+SELECT`。在 Help 页可以查看当前模式和切换提示。

### G6 的逐帧确认

1. 确认时间页已显示 `START TIME + FRAMES`，进入 RNG 页。按 `Y+下` 切到肩键模式，软重启后在标题画面按 `L+R` 暂停并松开两个键。
2. 以第二行 `Seed frame` 为准。每次按下、松开 R 只放行一个逻辑更新，可以依次选到 394、395、396。游戏可能隔一次更新才提交画面，`MT Advances` 仍显示游戏实际消耗的随机数次数，刷新时可能跳数。
3. 在目标帧先按住 A，再点 L 继续运行。也可按住 A 点 R 只放行一次，然后按 L 继续。请让游戏有时间读到 A。进入存档选择页后对照 `Used frame` 和 `Init seed`。前者是本次计算实际采用的帧号，启用预设并完成确认后才显示。
4. 保持同一存档、启动时间和主机时钟偏移，重复软重启，在相同帧确认并核对结果。再改用相邻帧确认，检查 seed 随帧号变化。394、395、396 帧分别对应启动时间加 6566、6583、6600 毫秒。

暂停时的 A+L 或 A+R 会记下按键前显示的帧，供接下来 180 次逻辑更新内的第一次存档页确认使用。使用后或软重启即清除。若未选择帧或选择已过期，就用游戏读时那一帧。只按 L 恢复后再按 A，游戏会继续计时。其他游戏和默认按键模式维持按下屏提交暂停的方式。

插件在 seed 生成路径上（XY 为 `0x00146F84`，ORAS 为 `0x001463E8`）返回系统函数所用的 1900 纪元毫秒值，游戏随后进行纪元换算，并应用本机时钟偏移和存档变量。比较 3DSTimeFinder 时，应使用同一存档变量和本机校准参数。[第六世代初始 seed 的计算](https://github.com/Admiral-Fish/RNGWriteups/blob/master/Gen%206/Initial%20Seeding.md)

G7 在主 SFMT 的 seed 输入准备处记录原生日历毫秒和 64 位 tick，事件为 `SeedInput`。应用预设时，`Gen7SeedOverride` 记录实际使用的毫秒和 tick。SFMT 初始化完成后，读取到的 seed 标为 `SeedObserved`。日志中的真实日历值使用 1900 纪元，游戏输入使用 2000 纪元，未知游戏值为 -1。

获得自己的解密、解压 ExeFS `code.bin` 后，可运行只读工具：

```text
python tools/inspect_time_code.py code.bin --title 00040000001B5000 --output report.json
```

输出文件散列、排除前 16 字节的候选指纹、上游身份标记匹配情况、共享时间页字面量和 tick SVC 的候选位置。**这些结果不是函数地址、ABI 或可安装适配器。** 工具不修改输入文件、不导出游戏字节、不自动生成可启用补丁。

每个未来的适配构建必须核实：Title ID、内部更新版本、代码指纹、原指令、ARM/Thumb、返回 ABI、单位/纪元、原函数路径、首读覆盖、存档/每日事件/惩罚路径、休眠及恢复。当前适配契约只覆盖 ARM 对齐补丁；不支持的布局必须拒绝。先校验所有位置再写入；任一写入或缓存同步失败会回滚，包括失败调用可能已经写入的部分。回滚失败必须中止启动，不能当作普通未启用继续执行。该事务目前仅在合成内存样本上测试，未接入任何商业游戏的时间函数。

G6 按游戏和更新版本选择 seed 生成路径，再校验主循环、读时调用、栈布局和 MT 初始化位置。时间路径校验失败时，时间页显示 `ORIGINAL`。

## 兼容性与验收状态

| 游戏 | 候选内部更新值 | 时间预设编辑/核心测试 | 游戏锁时、首读、免惩罚、软重置 |
| --- | ---: | --- | --- |
| Y | 5 | 已实现 | 可开启 MT 启动时间设置。二次确认性能及实机逐帧校准待验收 |
| X | 5 | 已实现 | MT 启动时间、标题逐帧与二次确认已接入，待实机验收 |
| 终极红宝石 / 始源蓝宝石 | 7 | 已实现 | MT 启动时间、标题逐帧与二次确认已接入，两版分开校验，待实机验收 |
| 太阳 / 月亮 | 2 | 已实现 | 3DSTimeFinder 主 SFMT seed 锁定。真机待验收 |
| 究极之日 / 究极之月 | 2 | 已实现 | 3DSTimeFinder 主 SFMT seed 锁定。真机待验收 |

内部更新值不是游戏界面上的 `1.x` 版本号。水晶 VC 和传送器保留原有功能，没有时间菜单；此功能不扩大其支持范围。未对其他插件或补丁组合做兼容验证。

G7 同一启动时间、Tick 和 Offset 对应同一个主 seed。标题动画和进游戏后的 SFMT 推进仍由游戏执行。其他未适配版本目前可使用日期预设和界面预览。

## 构建与核查

固定上游底座：`155de39c4b69de89a0f81381c60861bc21d10364`，Rust `nightly-2024-03-21`。CI 使用固定 digest 的 devkitARM/Rust 镜像，先复现上游构建，再 lint、测试并生成 3GX 与 3DSX。实际编译器版本及 libctru/3gxtool 指纹见产物的 `build-info.txt`。`.3dsx` 复用同一 Rust 日期解析及编辑函数，与游戏菜单没有第二套宽松解析器。

```text
make lint test
make
python -m unittest discover -s tests -v
```

源码测试覆盖日期所有日界两侧、闰日、非法输入、1900/2000 纪元、毫秒边界、长 tick 换算、重复命令、失败不改变状态、完整启动模拟会话、适配校验与回滚、有限日志、预设解析和编辑器 ABI。它们不替代实机验证。

公开资料：[GodMode9 导出/解密工具](https://github.com/d0k3/GodMode9#usage)、[libctru 时间实现](https://github.com/devkitPro/libctru/blob/1f8d386e375ce734e11a3199eb51b8c98cc7e93a/libctru/source/os.c)、[Luma 加载器 IPC](https://github.com/LumaTeam/Luma3DS/blob/144f55305ec3e62b6e25207865df527b31abae1e/sysmodules/rosalina/source/plugin/plgldr.c)。公开的[《月亮》逆向项目](https://github.com/gradenGnostic/pokemoon/blob/main/docs/PROGRESS.md)面向基础 1.0，不能直接当成本版更新构建的补丁表。
