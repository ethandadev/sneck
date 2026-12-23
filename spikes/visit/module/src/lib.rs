//! The smallest native module that Node can load. It exports the number 42.
//!
//! Extensions bring modules like this one, built and signed by other people.
//! The test app only has to show that the Node inside Sneck may load one.
//!
//! The functions come from the program that loads the module, so they are
//! looked up while it runs instead of being linked.

use std::ffi::{CStr, c_char, c_void};

type Value = *mut c_void;
type CreateUint32 = unsafe extern "C" fn(env: *mut c_void, number: u32, result: *mut Value) -> i32;
type SetNamedProperty =
    unsafe extern "C" fn(env: *mut c_void, object: Value, name: *const c_char, value: Value) -> i32;

#[cfg(unix)]
fn find(name: &CStr) -> *mut c_void {
    // SAFETY: the name ends with a zero byte.
    unsafe { libc::dlsym(libc::RTLD_DEFAULT, name.as_ptr()) }
}

#[cfg(windows)]
fn find(name: &CStr) -> *mut c_void {
    use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
    use windows::core::PCSTR;
    // SAFETY: the name ends with a zero byte. The module without a name is the
    // running program, which stays loaded.
    unsafe {
        GetModuleHandleW(None)
            .ok()
            .and_then(|program| GetProcAddress(program, PCSTR(name.as_ptr().cast())))
            .map_or(std::ptr::null_mut(), |function| function as *mut c_void)
    }
}

/// Node calls this when it loads the module.
///
/// # Safety
///
/// Only Node may call it, with its own environment and exports.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn napi_register_module_v1(env: *mut c_void, exports: Value) -> Value {
    let create = find(c"napi_create_uint32");
    let set = find(c"napi_set_named_property");
    if create.is_null() || set.is_null() {
        return exports;
    }
    // SAFETY: both have these types in the stable Node-API, and env and exports
    // come from Node.
    unsafe {
        let create: CreateUint32 = std::mem::transmute(create);
        let set: SetNamedProperty = std::mem::transmute(set);
        let mut answer: Value = std::ptr::null_mut();
        if create(env, 42, &mut answer) == 0 {
            set(env, exports, c"answer".as_ptr(), answer);
        }
    }
    exports
}
