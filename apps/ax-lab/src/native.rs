//! Narrow CF owners and read-only HIServices bindings. No system-wide AX handle.
use super::observe::{Error, Instance, Result};
use std::{ffi::c_void, os::unix::ffi::OsStrExt, path::Path, ptr::null};
type Ptr = *const c_void;

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFRelease(p: Ptr);
    fn CFRetain(p: Ptr) -> Ptr;
    fn CFGetTypeID(p: Ptr) -> usize;
    fn CFEqual(a: Ptr, b: Ptr) -> u8;
    fn CFStringCreateWithBytes(a: Ptr, b: *const u8, n: isize, encoding: u32, external: u8) -> Ptr;
    fn CFURLCreateFromFileSystemRepresentation(
        a: Ptr,
        b: *const u8,
        n: isize,
        directory: u8,
    ) -> Ptr;
    fn CFDictionaryCreate(
        a: Ptr,
        k: *const Ptr,
        v: *const Ptr,
        n: isize,
        kcb: Ptr,
        vcb: Ptr,
    ) -> Ptr;
    fn CFNumberCreate(a: Ptr, kind: i32, value: Ptr) -> Ptr;
    fn CFArrayGetTypeID() -> usize;
    fn CFArrayGetCount(a: Ptr) -> isize;
    fn CFArrayGetValueAtIndex(a: Ptr, i: isize) -> Ptr;
    static kCFBooleanTrue: Ptr;
}
#[link(name = "ApplicationServices", kind = "framework")]
unsafe extern "C" {
    fn AXIsProcessTrusted() -> u8;
    fn AXUIElementCreateApplication(pid: i32) -> Ptr;
    fn AXUIElementGetTypeID() -> usize;
    fn AXUIElementGetPid(e: Ptr, pid: *mut i32) -> i32;
    fn AXUIElementSetMessagingTimeout(e: Ptr, seconds: f32) -> i32;
    fn AXUIElementCopyAttributeValue(e: Ptr, key: Ptr, v: *mut Ptr) -> i32;
    fn AXUIElementCopyAttributeValues(
        e: Ptr,
        key: Ptr,
        start: isize,
        count: isize,
        v: *mut Ptr,
    ) -> i32;
}
#[link(name = "Security", kind = "framework")]
unsafe extern "C" {
    static kSecGuestAttributePid: Ptr;
    fn SecRequirementCreateWithString(s: Ptr, flags: u32, out: *mut Ptr) -> i32;
    fn SecStaticCodeCreateWithPath(url: Ptr, flags: u32, out: *mut Ptr) -> i32;
    fn SecStaticCodeCheckValidity(code: Ptr, flags: u32, req: Ptr) -> i32;
    fn SecCodeCopyGuestWithAttributes(host: Ptr, attrs: Ptr, flags: u32, out: *mut Ptr) -> i32;
    fn SecCodeCheckValidity(code: Ptr, flags: u32, req: Ptr) -> i32;
}
unsafe extern "C" {
    fn proc_pidpath(pid: i32, buf: *mut u8, n: u32) -> i32;
    fn proc_pidinfo(pid: i32, flavor: i32, arg: u64, buf: *mut BsdInfo, n: i32) -> i32;
    fn arc4random_buf(out: *mut u8, n: usize);
}
// sys/proc_info.h PROC_PIDTBSDINFO, Darwin arm64.
#[repr(C)]
#[derive(Default)]
struct BsdInfo {
    flags: u32,
    status: u32,
    exit: u32,
    pid: u32,
    parent: u32,
    ids: [u32; 7],
    comm: [u8; 16],
    name: [u8; 32],
    group: [u32; 6],
    seconds: u64,
    micros: u64,
}
const _: () = assert!(size_of::<BsdInfo>() == 136);

pub fn instance(pid: i32, expected: &Path) -> Result<Instance> {
    let mut b = BsdInfo::default();
    let mut path = [0; 4096];
    let n = size_of::<BsdInfo>() as i32;
    // SAFETY: Both buffers match the SDK layout and their reported lengths.
    let (size, len) = unsafe {
        (
            proc_pidinfo(pid, 3, 0, &mut b, n),
            proc_pidpath(pid, path.as_mut_ptr(), 4096),
        )
    };
    if size != n || len <= 0 {
        return Err(Error::Terminated);
    }
    if b.pid != pid as u32
        || b.parent != std::process::id()
        || path.get(..len as usize) != Some(expected.as_os_str().as_bytes())
    {
        return Err(Error::Application);
    }
    Ok(Instance {
        pid,
        start: (b.seconds, b.micros),
        alive: b.status != 5,
    })
}
pub fn nonce() -> String {
    let mut b = [0; 16];
    // SAFETY: writable stack buffer with exact length.
    unsafe { arc4random_buf(b.as_mut_ptr(), b.len()) };
    format!("{:032x}", u128::from_be_bytes(b))
}
pub fn trusted() -> bool {
    // SAFETY: non-prompting preflight on the observer itself.
    unsafe { AXIsProcessTrusted() != 0 }
}

struct Owned(Ptr);
impl Drop for Owned {
    fn drop(&mut self) {
        // SAFETY: every owner holds one Create/Copy or explicit retain.
        unsafe { CFRelease(self.0) }
    }
}
impl Owned {
    fn new(p: Ptr) -> Result<Self> {
        if p.is_null() {
            Err(Error::Unavailable)
        } else {
            Ok(Self(p))
        }
    }
    fn text(s: &str) -> Result<Self> {
        // SAFETY: CF copies the supplied UTF-8 bytes.
        Self::new(unsafe {
            CFStringCreateWithBytes(null(), s.as_ptr(), s.len() as isize, 0x08000100, 0)
        })
    }
    fn same(&self, p: Ptr) -> bool {
        // SAFETY: private callers supply live CF values.
        unsafe { CFEqual(self.0, p) != 0 }
    }
    fn security(f: impl FnOnce(*mut Ptr) -> i32) -> Result<Self> {
        let mut p = null();
        if f(&mut p) != 0 {
            return Err(Error::Signature);
        }
        Self::new(p)
    }
}

pub struct Requirement(Owned);
impl Requirement {
    pub fn check_file(path: &Path) -> Result<Self> {
        let hash = option_env!("ORD_AX_HELPER_CDHASH").ok_or(Error::Signature)?;
        Self::verify_file(path, hash)
    }
    fn verify_file(path: &Path, hash: &str) -> Result<Self> {
        if hash.len() != 40 || !hash.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(Error::Signature);
        }
        let expr = Owned::text(&format!(
            "identifier \"org.openrustdive.ax.helper\" and cdhash H\"{hash}\""
        ))?;
        let bytes = path.as_os_str().as_bytes();
        // SAFETY: all CF arguments stay alive through the synchronous Security calls.
        unsafe {
            let req = Owned::security(|out| SecRequirementCreateWithString(expr.0, 0, out))?;
            let url = Owned::new(CFURLCreateFromFileSystemRepresentation(
                null(),
                bytes.as_ptr(),
                bytes.len() as isize,
                0,
            ))?;
            let code = Owned::security(|out| SecStaticCodeCreateWithPath(url.0, 0, out))?;
            if SecStaticCodeCheckValidity(code.0, 0, req.0) != 0 {
                return Err(Error::Signature);
            }
            Ok(Self(req))
        }
    }
    pub fn live(&self, pid: i32) -> Result<()> {
        // SAFETY: kCFNumberSInt32Type is 3. Dictionary borrows key/value until guest lookup completes.
        unsafe {
            let num = Owned::new(CFNumberCreate(null(), 3, (&pid as *const i32).cast()))?;
            let attrs = Owned::new(CFDictionaryCreate(
                null(),
                &raw const kSecGuestAttributePid,
                &num.0,
                1,
                null(),
                null(),
            ))?;
            let code =
                Owned::security(|out| SecCodeCopyGuestWithAttributes(null(), attrs.0, 0, out))?;
            if SecCodeCheckValidity(code.0, 0, self.0.0) != 0 {
                return Err(Error::Signature);
            }
            Ok(())
        }
    }
}

pub struct Element(Owned, &'static str);
impl Element {
    fn checked(v: Owned, pid: i32, scope: &'static str) -> Result<Self> {
        let mut actual = 0;
        // SAFETY: test CF type before using AX operations. Timeout only affects this client reference.
        unsafe {
            if CFGetTypeID(v.0) != AXUIElementGetTypeID()
                || AXUIElementGetPid(v.0, &mut actual) != 0
                || pid != actual
            {
                return Err(Error::Element);
            }
            if AXUIElementSetMessagingTimeout(v.0, 0.15) != 0 {
                return Err(Error::Timeout);
            }
        }
        Ok(Self(v, scope))
    }
    pub fn app(pid: i32) -> Result<Self> {
        // SAFETY: only for our validated unreaped child.
        Self::checked(
            Owned::new(unsafe { AXUIElementCreateApplication(pid) })?,
            pid,
            "application",
        )
    }
    fn attr(&self, key: &str) -> Result<Owned> {
        self.read(key, false)
    }
    pub fn candidate_id(&self, expected: &str) -> Result<bool> {
        Ok(self
            .read("AXIdentifier", true)?
            .same(Owned::text(expected)?.0))
    }
    fn read(&self, key: &str, optional: bool) -> Result<Owned> {
        let name = Owned::text(key)?;
        let mut v = null();
        // SAFETY: valid element, constant key and output slot. Bound children at the API.
        let code = unsafe {
            if key == "AXChildren" {
                AXUIElementCopyAttributeValues(self.0.0, name.0, 0, 8, &mut v)
            } else {
                AXUIElementCopyAttributeValue(self.0.0, name.0, &mut v)
            }
        };
        // Attribute names and scope are static application constants. Never log AX content.
        if code != 0 && !((optional || key == "AXSubrole") && matches!(code, -25205 | -25212)) {
            eprintln!("AX failure scope={} attribute={key} code={code}", self.1);
        }
        match code {
            0 => Owned::new(v),
            -25204 => Err(Error::Timeout),
            -25211 => Err(Error::Permission),
            -25205 | -25212 => Err(Error::Absent),
            _ => Err(Error::Element),
        }
    }
    pub fn matches(&self, key: &str, expected: &str) -> Result<bool> {
        Ok(self.attr(key)?.same(Owned::text(expected)?.0))
    }
    pub fn same(&self, other: &Self) -> bool {
        self.0.same(other.0.0)
    }
    pub fn focused(&self, pid: i32) -> Result<Self> {
        // SAFETY: system Boolean constant is immortal.
        require_frontmost(self.attr("AXFrontmost")?.same(unsafe { kCFBooleanTrue }))?;
        Self::checked(self.attr("AXFocusedWindow")?, pid, "window")
    }
    pub fn children(&self, pid: i32) -> Result<Vec<Self>> {
        let array = self.attr("AXChildren")?;
        // SAFETY: bounds and type checked, retain each borrowed child before array drops.
        unsafe {
            if CFGetTypeID(array.0) != CFArrayGetTypeID() {
                return Err(Error::Element);
            }
            let count = CFArrayGetCount(array.0);
            if !(1..8).contains(&count) {
                return Err(Error::Element);
            }
            (0..count)
                .map(|i| {
                    Self::checked(
                        Owned::new(CFRetain(CFArrayGetValueAtIndex(array.0, i)))?,
                        pid,
                        "child",
                    )
                })
                .collect()
        }
    }
}
#[repr(C)]
#[derive(Default)]
struct Usage {
    time: [i64; 4],
    rss: i64,
    rest: [i64; 13],
}
unsafe extern "C" {
    fn getrusage(who: i32, out: *mut Usage) -> i32;
}
pub fn usage(child: bool) -> Option<(f64, i64)> {
    let mut r = Usage::default();
    // SAFETY: Darwin 64-bit struct rusage contains two timevals and fourteen longs.
    if unsafe { getrusage(if child { -1 } else { 0 }, &mut r) } != 0 {
        return None;
    }
    let [us, uu, ss, su] = r.time;
    Some(((us + ss) as f64 + (uu + su) as f64 / 1e6, r.rss))
}

fn require_frontmost(frontmost: bool) -> Result<()> {
    if frontmost { Ok(()) } else { Err(Error::Focus) }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn focus_loss_aborts_before_window_selection() {
        assert_eq!(require_frontmost(false), Err(Error::Focus));
        assert_eq!(require_frontmost(true), Ok(()));
    }
    #[test]
    fn reject_wrong_signed_application() {
        let exe = std::env::current_exe().unwrap();
        assert!(matches!(
            Requirement::verify_file(&exe, &"0".repeat(40)),
            Err(Error::Signature)
        ));
    }
    #[test]
    fn malformed_pin() {
        assert!(matches!(
            Requirement::verify_file(Path::new("."), "bad"),
            Err(Error::Signature)
        ));
    }
}
