# Zig 0.17.1 notes for this repo

The installed compiler is Zig 0.17.1 (`C:\Users\Galaxy\.zvm\0.17.1`). Its std source in `lib/std` is the source of truth. Grep it before you use any std API. Sources: the official 0.16.0 and 0.17.0 release notes on ziglang.org.

## Rules for this repo
- The library is built with `zig build-lib zig/src/root.zig -target x86_64-windows-msvc` from `build.rs`. There is no build.zig.
- `@cImport` was removed in 0.17. Write Win32, COM, D3D and GL declarations by hand in `zig/src/win.zig` or in the backend file.
- Take vtable order and struct layout from the real headers:
  - Windows SDK: `C:\Program Files (x86)\Windows Kits\10\Include\10.0.26100.0\um\` (for example d3d10.h, dxgi.h, d3dcompiler.h, Xinput.h, audioclient.h, mmdeviceapi.h).
  - MinGW copies shipped with Zig: `C:\Users\Galaxy\.zvm\0.17.1\lib\libc\include\any-windows-any\` (for example d3d9.h, d3d9types.h, d3d9caps.h, GL/gl.h).
  - GL 3.3 core entry points and enums come from the Khronos registry values. The WGL ARB constants are `WGL_CONTEXT_MAJOR_VERSION_ARB=0x2091`, `MINOR=0x2092`, `PROFILE_MASK=0x9126`, `CORE_PROFILE_BIT=0x1`.
- For OS work, prefer raw Win32 calls over std: threads (`CreateThread`), events, `LoadLibraryW`/`GetProcAddress`, QPC, file IO. Since 0.16, std routes I/O, sync and processes through `std.Io`, and a C-ABI library has no Io instance.
- Use `callconv(.winapi)` for Win32 and COM functions and `callconv(.c)` for exports. Both compile on 0.17.1, and this was verified.
- `std.ArrayList(T)` is unmanaged: start it with `.empty`, then call `append(gpa, x)` and `deinit(gpa)`. Use `std.heap.page_allocator` or an arena built on it.

## Changes since 0.15 that matter here
- `@intFromEnum` → `@backingInt`, `@enumFromInt` → `@fromBackingInt`. The old names are deprecated.
- `@bitCast` to or from an extern struct or extern union is now a compile error. Use `@ptrCast` on a pointer, or `std.mem.bytesAsValue`.
- `@bitCast` that involves arrays or vectors follows new logical-bit rules. Avoid it.
- `@intFromFloat` is deprecated. Use `@trunc`/`@floor`/`@round`/`@ceil`, which now produce an int when the result type is an int.
- `@floatFromInt` is still valid. Small ints (for example u24 → f32) coerce implicitly.
- `a ** n` array repetition was removed. Use `var x: [N]T = @splat(v);`.
- `errdefer |e|` capture was removed. `void{}` was removed: write `{}`. `i0` was removed.
- `@Type` was removed. Use `@Int`, `@Struct`, `@Enum`, `@Pointer` and the other specific builtins.
- `@hasDecl` now only sees `pub` decls.
- In extern contexts, enums and packed types need an explicit backing type: `enum(u32)`, `packed struct(u32)`.
- Returning a pointer to a local is a compile error.
- `std.builtin` was renamed `std.lang`, and `OptimizeMode` became `std.lang.Optimize` (`.debug/.safe/.fast/.small`).
- `ArrayList.getLast()` became `last()`, which returns `?T`. `getLastOrNull` was removed.
- `std.heap.DebugAllocator` is deprecated in favour of `SafeAllocator`. `StackFallbackAllocator` became `BufferFirstAllocator`.
- Thread sync primitives moved under `std.Io` (`Io.Mutex`, `Io.Event`, ...). Use Win32 primitives instead.
- `std.fmt.bufPrintZ` → `bufPrintSentinel`.
- `std.mem` "indexOf*" functions were renamed "find*". Grep `lib/std/mem.zig` for the current names.

## Panic-free Zig
Never write any of these: `unreachable`, `@panic`, `.?`, `catch unreachable`, `orelse unreachable`, or `@intCast` on a value that is not range-checked first. Return error codes (`api.ERR_*`) across the C ABI. Check every length before you index or slice.
