//! Windows shell work: folders, shortcuts, the list of installed programs and message boxes.
use crate::paint::wide;
use std::ffi::c_void;
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};

type Ptr = *mut c_void;
pub(crate) type Guid = [u8; 16];

const PROGRAM: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\Manian";
const USER: isize = 0x8000_0001_u32 as i32 as isize;
const SHELL_LINK: Guid = [0x01, 0x14, 0x02, 0, 0, 0, 0, 0, 0xC0, 0, 0, 0, 0, 0, 0, 0x46];
const LINK_W: Guid = [0xF9, 0x14, 0x02, 0, 0, 0, 0, 0, 0xC0, 0, 0, 0, 0, 0, 0, 0x46];
const PERSIST_FILE: Guid = [0x0B, 0x01, 0, 0, 0, 0, 0, 0, 0xC0, 0, 0, 0, 0, 0, 0, 0x46];
const OPEN_DIALOG: Guid = [0x9C, 0x5A, 0x1C, 0xDC, 0x8A, 0xE8, 0xDE, 0x4D, 0xA5, 0xA1, 0x60, 0xF8, 0x2A, 0x20, 0xAE, 0xF7];
const FILE_DIALOG: Guid = [0x88, 0x72, 0x7C, 0xD5, 0xAD, 0xD4, 0x68, 0x47, 0xBE, 0x02, 0x9D, 0x96, 0x95, 0x32, 0xD9, 0x60];
const DESKTOP: Guid = [0x3A, 0xCC, 0xBF, 0xB4, 0x2C, 0xDB, 0x4C, 0x42, 0xB0, 0x29, 0x7F, 0xE9, 0x9A, 0x87, 0xC6, 0x41];
const PROGRAMS: Guid = [0x77, 0x5D, 0x7F, 0xA7, 0x2B, 0x2E, 0xC3, 0x44, 0xA6, 0xA2, 0xAB, 0xA6, 0x01, 0x05, 0x4A, 0x51];
const LOCAL: Guid = [0x85, 0x27, 0xB3, 0xF1, 0xBA, 0x6F, 0xCF, 0x4F, 0x9D, 0x55, 0x7B, 0x8E, 0x7F, 0x15, 0x70, 0x91];

#[link(name = "ole32")]
unsafe extern "system" {
    fn CoInitializeEx(r: Ptr, how: u32) -> i32;
    fn CoCreateInstance(class: *const Guid, outer: Ptr, context: u32, id: *const Guid, out: *mut Ptr) -> i32;
    fn CoTaskMemFree(p: Ptr);
}
#[link(name = "shell32")]
unsafe extern "system" {
    fn SHGetKnownFolderPath(id: *const Guid, flags: u32, token: Ptr, out: *mut *mut u16) -> i32;
    fn ShellExecuteW(w: Ptr, verb: *const u16, file: *const u16, args: *const u16, dir: *const u16, show: i32) -> isize;
}
#[link(name = "advapi32")]
unsafe extern "system" {
    fn RegSetKeyValueW(root: isize, key: *const u16, name: *const u16, kind: u32, data: *const c_void, n: u32) -> i32;
    fn RegGetValueW(root: isize, key: *const u16, name: *const u16, flags: u32, kind: *mut u32, data: *mut c_void, n: *mut u32) -> i32;
    fn RegDeleteTreeW(root: isize, key: *const u16) -> i32;
}
#[link(name = "user32")]
unsafe extern "system" {
    fn MessageBoxW(w: Ptr, text: *const u16, title: *const u16, kind: u32) -> i32;
}
#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetDiskFreeSpaceExW(dir: *const u16, free: *mut u64, total: *mut u64, all: *mut u64) -> i32;
    fn GetUserDefaultUILanguage() -> u16;
}

pub fn turkish() -> bool {
    unsafe { GetUserDefaultUILanguage() & 0x3FF == 0x1F }
}
pub fn tell(text: &str) {
    unsafe { MessageBoxW(null_mut(), wide(text).as_ptr(), wide("Manian").as_ptr(), 0x30) };
}
/// Opens a folder or a file with whatever Windows uses for it.
pub fn open(path: &Path) -> bool {
    unsafe { ShellExecuteW(null_mut(), wide("open").as_ptr(), wide(&path.display().to_string()).as_ptr(), null(), null(), 1) > 32 }
}
unsafe fn taken(p: *mut u16) -> Option<String> {
    if p.is_null() {
        return None;
    }
    let n = (0..32768).take_while(|i| unsafe { *p.add(*i) } != 0).count();
    let s = String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(p, n) });
    unsafe { CoTaskMemFree(p.cast()) };
    Some(s)
}
fn known(id: &Guid) -> Option<PathBuf> {
    let mut p = null_mut();
    unsafe {
        SHGetKnownFolderPath(id, 0, null_mut(), &mut p);
        taken(p).map(PathBuf::from)
    }
}
pub fn local() -> Option<PathBuf> {
    known(&LOCAL)
}
/// Where the shortcuts go: the desktop and the Start menu.
pub fn shortcut_paths() -> [Option<PathBuf>; 2] {
    [&DESKTOP, &PROGRAMS].map(|g| known(g).map(|p| p.join("Manian.lnk")))
}
/// Free bytes on the drive that would hold `dir`.
pub fn free_space(dir: &Path) -> Option<u64> {
    let near = dir.ancestors().find(|p| p.is_dir())?;
    let mut free = 0;
    unsafe { GetDiskFreeSpaceExW(wide(&near.display().to_string()).as_ptr(), &mut free, null_mut(), null_mut()) != 0 }.then_some(free)
}

/// A COM object, released when dropped.
pub(crate) struct Com(pub Ptr);
impl Com {
    fn new(class: &Guid, id: &Guid) -> Option<Self> {
        let mut p = null_mut();
        unsafe {
            CoInitializeEx(null_mut(), 2);
            (CoCreateInstance(class, null_mut(), 1, id, &mut p) == 0 && !p.is_null()).then(|| Self(p))
        }
    }
    /// The `i`th method; `F` must be its true signature.
    pub unsafe fn method<F: Copy>(&self, i: usize) -> F {
        unsafe {
            let table = *(self.0 as *const *const Ptr);
            std::mem::transmute_copy(&*table.add(i))
        }
    }
}
impl Drop for Com {
    fn drop(&mut self) {
        unsafe { self.method::<unsafe extern "system" fn(Ptr) -> u32>(2)(self.0) };
    }
}

pub fn shortcut(link: &Path, target: &Path, about: &str) -> bool {
    type Text = unsafe extern "system" fn(Ptr, *const u16) -> i32;
    let Some(l) = Com::new(&SHELL_LINK, &LINK_W) else { return false };
    let (file, dir) = (wide(&target.display().to_string()), wide(&target.parent().unwrap_or(target).display().to_string()));
    let mut p = null_mut();
    unsafe {
        let good = l.method::<Text>(20)(l.0, file.as_ptr()) == 0 && l.method::<Text>(9)(l.0, dir.as_ptr()) == 0 && l.method::<Text>(7)(l.0, wide(about).as_ptr()) == 0;
        if !good || l.method::<unsafe extern "system" fn(Ptr, *const Guid, *mut Ptr) -> i32>(0)(l.0, &PERSIST_FILE, &mut p) != 0 {
            return false;
        }
        let f = Com(p);
        f.method::<unsafe extern "system" fn(Ptr, *const u16, i32) -> i32>(6)(f.0, wide(&link.display().to_string()).as_ptr(), 1) == 0
    }
}
/// Lets the user choose a folder.
pub fn choose_folder(title: &str) -> Option<PathBuf> {
    let d = Com::new(&OPEN_DIALOG, &FILE_DIALOG)?;
    let (mut options, mut item, mut name) = (0u32, null_mut(), null_mut());
    unsafe {
        d.method::<unsafe extern "system" fn(Ptr, *mut u32) -> i32>(10)(d.0, &mut options);
        d.method::<unsafe extern "system" fn(Ptr, u32) -> i32>(9)(d.0, options | 0x60);
        d.method::<unsafe extern "system" fn(Ptr, *const u16) -> i32>(17)(d.0, wide(title).as_ptr());
        if d.method::<unsafe extern "system" fn(Ptr, Ptr) -> i32>(3)(d.0, null_mut()) != 0 || d.method::<unsafe extern "system" fn(Ptr, *mut Ptr) -> i32>(20)(d.0, &mut item) != 0 {
            return None;
        }
        let i = Com(item);
        i.method::<unsafe extern "system" fn(Ptr, u32, *mut *mut u16) -> i32>(5)(i.0, 0x8005_8000, &mut name);
        taken(name).map(PathBuf::from)
    }
}

/// Entry in the list of installed programs.
pub fn register(dir: &Path, size: u64) -> bool {
    let key = wide(PROGRAM);
    let show = |p: &Path| p.display().to_string();
    let undo = dir.join("uninstall.exe");
    let texts = [
        ("DisplayName", "Manian".to_string()),
        ("DisplayVersion", crate::VERSION.to_string()),
        ("DisplayIcon", show(&dir.join(crate::LAUNCHER))),
        ("InstallLocation", show(dir)),
        ("UninstallString", format!("\"{}\"", show(&undo))),
        ("QuietUninstallString", format!("\"{}\" --silent", show(&undo))),
    ];
    let a = texts.iter().all(|(k, v)| {
        let v = wide(v);
        unsafe { RegSetKeyValueW(USER, key.as_ptr(), wide(k).as_ptr(), 1, v.as_ptr().cast(), v.len() as u32 * 2) == 0 }
    });
    let b = [("EstimatedSize", (size / 1024) as u32), ("NoModify", 1), ("NoRepair", 1)]
        .iter()
        .all(|(k, v)| unsafe { RegSetKeyValueW(USER, key.as_ptr(), wide(k).as_ptr(), 4, (v as *const u32).cast(), 4) == 0 });
    a && b
}
/// Folder of an earlier installation.
pub fn registered() -> Option<PathBuf> {
    let mut buf = [0u16; 1024];
    let mut n = 2048;
    let found = unsafe { RegGetValueW(USER, wide(PROGRAM).as_ptr(), wide("InstallLocation").as_ptr(), 2, null_mut(), buf.as_mut_ptr().cast(), &mut n) == 0 };
    let text = String::from_utf16_lossy(&buf.iter().copied().take_while(|c| *c != 0).collect::<Vec<_>>());
    (found && !text.is_empty()).then(|| PathBuf::from(text))
}
/// Whether Windows is set to let things shine through.
pub fn clear() -> bool {
    let (mut v, mut n) = (0u32, 4);
    let key = wide("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize");
    unsafe { RegGetValueW(USER, key.as_ptr(), wide("EnableTransparency").as_ptr(), 0x10, null_mut(), (&raw mut v).cast(), &mut n) == 0 && v == 1 }
}
pub fn unregister() {
    unsafe { RegDeleteTreeW(USER, wide(PROGRAM).as_ptr()) };
}
