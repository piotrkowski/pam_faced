use std::{
    ffi::{CStr, c_char, c_int, c_void},
    ptr,
    time::Duration,
};

const PAM_SUCCESS: c_int = 0;
const PAM_SYSTEM_ERR: c_int = 4;
const PAM_AUTH_ERR: c_int = 7;
const PAM_AUTHINFO_UNAVAIL: c_int = 9;
const PAM_USER: c_int = 2;
const PAM_RHOST: c_int = 4;

#[link(name = "pam")]
unsafe extern "C" {
    fn pam_get_item(handle: *const c_void, item: c_int, value: *mut *const c_void) -> c_int;
}

fn timeout(arg: &str) -> Option<Duration> {
    let seconds = arg.strip_prefix("timeout=")?.parse::<u64>().ok()?;
    (1..=10)
        .contains(&seconds)
        .then(|| Duration::from_secs(seconds))
}

#[unsafe(no_mangle)]
unsafe extern "C" fn pam_sm_authenticate(
    handle: *mut c_void,
    _flags: c_int,
    argc: c_int,
    argv: *const *const c_char,
) -> c_int {
    std::panic::catch_unwind(|| {
        if handle.is_null() {
            return PAM_SYSTEM_ERR;
        }
        let budget = match argc {
            0 => Duration::from_secs(3),
            1 if !argv.is_null() && !unsafe { *argv }.is_null() => {
                let Some(duration) = unsafe { CStr::from_ptr(*argv) }
                    .to_str()
                    .ok()
                    .and_then(timeout)
                else {
                    return PAM_SYSTEM_ERR;
                };
                duration
            }
            _ => return PAM_SYSTEM_ERR,
        };
        let mut host = ptr::null();
        let mut user = ptr::null();
        if unsafe { pam_get_item(handle, PAM_RHOST, &mut host) } != PAM_SUCCESS
            || (!host.is_null() && unsafe { *host.cast::<u8>() } != 0)
            || unsafe { pam_get_item(handle, PAM_USER, &mut user) } != PAM_SUCCESS
            || user.is_null()
        {
            return PAM_AUTH_ERR;
        }
        let Ok(name) = unsafe { CStr::from_ptr(user.cast()) }.to_str() else {
            return PAM_AUTH_ERR;
        };
        match super::verify(name, budget, |_| {}) {
            Ok(true) => PAM_SUCCESS,
            Ok(false) => PAM_AUTH_ERR,
            Err(_) => PAM_AUTHINFO_UNAVAIL,
        }
    })
    .unwrap_or(PAM_SYSTEM_ERR)
}

#[unsafe(no_mangle)]
extern "C" fn pam_sm_setcred(_: *mut c_void, _: c_int, _: c_int, _: *const *const c_char) -> c_int {
    PAM_SUCCESS
}
