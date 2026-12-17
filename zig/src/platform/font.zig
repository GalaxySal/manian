const api = @import("../api.zig");

pub fn rasterize(desc: *api.FontDesc) u32 {
    _ = desc;
    return api.ERR_UNSUPPORTED;
}
