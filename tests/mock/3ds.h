#pragma once
#include <stdint.h>
#include <stdbool.h>
#include <stddef.h>
typedef uint8_t u8;
typedef uint16_t u16;
typedef uint32_t u32;
typedef volatile u32 vu32;
typedef uint64_t u64;
typedef int32_t s32;
typedef int64_t s64;
typedef s32 Result;
typedef u32 Handle;
typedef u64 FS_Archive;
typedef struct { const char *text; } FS_Path;
typedef struct { u32 base_addr, size, perm; } MemInfo;
typedef struct { u32 flags; } PageInfo;
enum {
    KEY_A = 1 << 0,
    KEY_SELECT = 1 << 2,
    KEY_START = 1 << 3,
    KEY_DUP = 1 << 6,
    KEY_DDOWN = 1 << 7,
    KEY_R = 1 << 8,
    KEY_L = 1 << 9,
    KEY_Y = 1 << 11,
    KEY_ZL = 1 << 14,
    KEY_ZR = 1 << 15,
    MEMPERM_READ = 1,
    MEMPERM_WRITE = 2,
    MEMPERM_DONTCARE = 0x10000000,
};
#define OS_MAP_AREA_BEGIN 0x10000000u
#define OS_MAP_AREA_END 0x14000000u
Handle *srvGetSessionHandle(void);
Result svcGetSystemInfo(s64 *, u32, s32);
Result IRRST_GetHandles(Handle *, Handle *);
Result IRRST_Initialize(u32, u8);
void mappableInit(u32, u32);
void *mappableAlloc(size_t);
void mappableFree(void *);
Result svcMapMemoryBlock(Handle, u32, u32, u32);
Result svcUnmapMemoryBlock(Handle, u32);
#define CUR_PROCESS_HANDLE 0xffff8001u
#define U64_MAX UINT64_MAX
#define R_FAILED(r) ((r) < 0)
#define R_SUCCEEDED(r) ((r) >= 0)
#define R_SUMMARY(r) (-(r))
#define RS_NOTFOUND 2
#define ARCHIVE_SDMC 1
#define PATH_EMPTY 0
#define PATH_ASCII 1
#define FS_OPEN_READ 1
#define FS_OPEN_WRITE 2
#define FS_OPEN_CREATE 4
#define FS_WRITE_FLUSH 1
#define IPC_BUFFER_R 1
Result fsInit(void);
void fsExit(void);
FS_Path fsMakePath(int type, const char *path);
Result FSUSER_OpenArchive(FS_Archive *, int, FS_Path);
Result FSUSER_CloseArchive(FS_Archive);
Result FSUSER_OpenFile(Handle *, FS_Archive, FS_Path, u32, u32);
Result FSUSER_CreateDirectory(FS_Archive, FS_Path, u32);
Result FSUSER_DeleteFile(FS_Archive, FS_Path);
Result FSUSER_RenameFile(FS_Archive, FS_Path, FS_Archive, FS_Path);
Result FSFILE_GetSize(Handle, u64 *);
Result FSFILE_Read(Handle, u32 *, u64, void *, u32);
Result FSFILE_SetSize(Handle, u64);
Result FSFILE_Write(Handle, u32 *, u64, const void *, u32, u32);
Result FSFILE_Close(Handle);
Result svcCreateMutex(Handle *, bool);
Result svcWaitSynchronization(Handle, s64);
Result svcReleaseMutex(Handle);
void svcSleepThread(s64);
Result svcQueryMemory(MemInfo *, PageInfo *, u32);
Result svcFlushProcessDataCache(Handle, u32, u32);
u64 svcGetSystemTick(void);
u64 osGetTime(void);
Result svcConnectToPort(Handle *, const char *);
u32 *getThreadCommandBuffer(void);
u32 IPC_MakeHeader(u32, u32, u32);
u32 IPC_Desc_Buffer(u32, u32);
Result svcSendSyncRequest(Handle);
Result svcCloseHandle(Handle);
