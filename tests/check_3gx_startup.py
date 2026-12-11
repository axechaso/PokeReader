"""Smoke-test a packed plugin without a game image (requires Python unicorn).

Run python tests/check_3gx_startup.py out/default.3gx after building.
"""
import struct
import sys
from pathlib import Path

from unicorn import Uc, UC_ARCH_ARM, UC_HOOK_CODE, UC_MODE_ARM
from unicorn.arm_const import (
    UC_ARM_REG_C1_C0_2, UC_ARM_REG_FPEXC,
    UC_ARM_REG_LR, UC_ARM_REG_PC, UC_ARM_REG_R0, UC_ARM_REG_R1,
    UC_ARM_REG_R2, UC_ARM_REG_R3, UC_ARM_REG_R4, UC_ARM_REG_SP,
)


def load_plugin(image):
    cpu = Uc(UC_ARCH_ARM, UC_MODE_ARM)
    cpu.reg_write(UC_ARM_REG_C1_C0_2, 0xF00000)
    cpu.reg_write(UC_ARM_REG_FPEXC, 0x40000000)
    cpu.mem_map(0x07000000, 0x100000)
    cpu.mem_map(0x0FFF0000, 0x10000)
    offsets = struct.unpack_from("<6I", image, 0x58)
    address = 0x07000100
    for offset, length in zip(offsets[:3], offsets[3:]):
        cpu.mem_write(address, image[offset:offset + length])
        address += length
    count, table, strings = struct.unpack_from("<3I", image, 0x88)
    symbols = {}
    for index in range(count):
        address, _, name = struct.unpack_from("<3I", image, table + index * 12)
        start = strings + name
        symbols[image[start:image.index(b"\0", start)].decode()] = address
    return cpu, symbols


def check(image, entry_sp):
    cpu, sym = load_plugin(image)
    read, write = cpu.reg_read, cpu.reg_write
    paths = []

    def filesystem(uc, address, _size, _user):
        result = 0
        if address == sym["FSUSER_OpenArchive"]:
            uc.mem_write(read(UC_ARM_REG_R0), struct.pack("<Q", 1))
        elif address == sym["FSUSER_OpenFile"]:
            # FS_Path follows the archive handle, on the stack.
            kind, size, pointer = struct.unpack("<B3xII", uc.mem_read(read(UC_ARM_REG_SP), 12))
            assert kind == 3 and 0 < size < 128
            paths.append(bytes(uc.mem_read(pointer, size)))
            result = 0xC8804478  # file not found
        write(UC_ARM_REG_R0, result)
        write(UC_ARM_REG_PC, read(UC_ARM_REG_LR))

    for name in ("fsInit", "FSUSER_OpenArchive", "FSUSER_OpenFile", "FSUSER_CloseArchive", "fsExit"):
        cpu.hook_add(UC_HOOK_CODE, filesystem, begin=sym[name], end=sym[name])

    # Stop at the real C boundary, substituting only the parts of main that
    # require a game. Keep the actual startup stack and SD path construction.
    sentinel = 0x0FFF0100
    cpu.mem_write(entry_sp, struct.pack("<I", 0x12345678))
    write(UC_ARM_REG_R4, 0xAABBCCDD)
    write(UC_ARM_REG_LR, sentinel)
    write(UC_ARM_REG_SP, entry_sp)
    cpu.emu_start(sym["_start"], sym["main"], count=100000)
    assert read(UC_ARM_REG_PC) == sym["main"]
    stack, resume = read(UC_ARM_REG_SP), read(UC_ARM_REG_LR)
    assert read(UC_ARM_REG_R0) == 0x12345678
    assert stack % 8 == 0, f"misaligned C entry at {stack:#x}"
    for backup in (0, 1):
        write(UC_ARM_REG_SP, stack - 8)
        cpu.mem_write(stack - 8, struct.pack("<I", 512))
        write(UC_ARM_REG_R0, 0x001B5100)
        write(UC_ARM_REG_R1, 0x00040000)
        write(UC_ARM_REG_R2, backup)
        write(UC_ARM_REG_R3, 0x0FFF1000)
        write(UC_ARM_REG_LR, resume)
        cpu.emu_start(sym["host_tl_load"], resume, count=100000)
        assert read(UC_ARM_REG_PC) == resume and read(UC_ARM_REG_SP) == stack - 8
        assert read(UC_ARM_REG_R0) == 0
    assert paths == [b"/3ds/PokeReader/time-lock/00040000001B5100." + ext + b"\0"
                     for ext in (b"ini", b"bak")], paths
    write(UC_ARM_REG_SP, stack)
    cpu.emu_start(resume, sentinel, count=20)
    assert read(UC_ARM_REG_PC) == sentinel and read(UC_ARM_REG_SP) == entry_sp
    assert read(UC_ARM_REG_R4) == 0xAABBCCDD
    print(f"PASS loader SP {entry_sp:#x}, C SP {stack:#x}, primary + backup, loader return")


if __name__ == "__main__":
    plugin = Path(sys.argv[1]).read_bytes()
    for sp in (0x0FFFFFFC, 0x0FFFFFF8):
        check(plugin, sp)
