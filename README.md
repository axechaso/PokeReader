# PokeReader

**简体中文版** · [安装说明和按键](docs/zh-CN.md) · [G7 与 3DSTimeFinder](docs/gen7-timefinder.zh-CN.md)

The Chinese plugin includes its own 12-pixel bitmap font. On supported Gen 6 games the live timer appears on the main menu until seed confirmation and stays available on the Seed RNG page.

PokeReader is a 3gx plugin that allows viewing information about 3ds Pokemon games, such as:

- RNG states
- Party/Wild Pokemon
- Trainer info

This information can be used to RNG shiny and high IV Pokemon, similar to lua scripts on emulators.

## Seed RNG

Open **Seed RNG** to set the launch time for the current game. Press **A** to edit. **L/R** select the field, **Up/Down** add or subtract one, and **X/Y** subtract or add ten. **A** saves and locks the time. **B** cancels the edit on this page. **Left** discards the draft and returns to the main menu. Press **X** outside the editor to unlock.

In Pokémon X/Y (remaster 5) and Omega Ruby/Alpha Sapphire (remaster 7), waiting at the title screen advances the seed clock. Returning to the title with **B** continues the count. On New 3DS and New 2DS XL, press **Y+Down** while running to switch between **Start+Select** and **ZL+ZR** for pause. The **RNG** page shows the seed hash and save variable used with TinyFinder.

On Gen 7 remaster 2, press **Y** on a native launch to save its Tick and Offset. Copy the pair to 3DSTimeFinder, enter the launch time it finds on the same page, save and soft reset. The Offset is in milliseconds. [Gen 7 Time Finder guide](docs/gen7-timefinder.zh-CN.md)

See the [Chinese development guide](docs/time-lock-development.zh-CN.md) for installation, controls, testing and the remaining acceptance work. Existing RNG views and frame controls remain available on recognized builds. Game version, code identity probes and hook shapes are checked before installation.

## Commands

- Start + Up (D-Pad): Show/Hide the plugin
- X + Y: Lock/Unlock inputs to the plugin
- D-Pad keys: Navigate the plugin when unlocked (right & left to get in and out of the different tabs)
- Start + Select: Pause game and enable manual frame advancing
- Select: Advance one frame while paused
- Start or A: Unpause game
- In G6 shoulder mode, ZL + ZR pauses, ZR advances one frame, and ZL or A resumes. If the extra buttons are unavailable, Start + Select stays active.
- SOS Menu Commands:
    - X + Right (D-Pad): Set SOS Caller slot to current Ally slot
    - X + Up/Down: Manually increment/decrement Caller slot

## Installing

1. Update to the latest [Luma](https://github.com/LumaTeam/Luma3DS/releases) or set up [Citra](https://github.com/citra-emu/citra).
1. Download and unzip the [latest PokeReader release](https://github.com/zaksabeast/PokeReader/releases/latest).
1. Copy `default.3gx` to `/luma/plugins/default.3gx` on your sd card (create the directory if it doesn't exist).

## Building

1. Install rust and the armv6k-nintendo-3ds target, devkitarm, and [3gxtool](https://gitlab.com/thepixellizeross/3gxtool)
1. Run `make`

## Credits

Thanks to these projects, teams, and individuals for being great resources:

- [PKHeX](https://github.com/kwsch/PKHeX/) for Pokemon related documentation, examples, and code
- [ShinySylveon04](https://github.com/ShinySylveon04/) for building most of the UI
- [Bambo-Rambo for the DexNav and Radar addresses](https://github.com/Bambo-Rambo/TinyFinder/blob/99917164b43bf79bd7432b271cced7a4d62b8431/Subforms/NTR/NtrClient.cs#L319-L326)
