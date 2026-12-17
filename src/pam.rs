use std::{
    ffi::{CStr, CString, c_char, c_int, c_void},
    ptr,
    time::Duration,
};

const PAM_SUCCESS: c_int = 0;
const PAM_SYSTEM_ERR: c_int = 4;
const PAM_AUTH_ERR: c_int = 7;
const PAM_AUTHINFO_UNAVAIL: c_int = 9;
const PAM_SILENT: c_int = 0x8000;
const PAM_TEXT_INFO: c_int = 4;
const PAM_USER: c_int = 2;
const PAM_RHOST: c_int = 4;

#[link(name = "pam")]
unsafe extern "C" {
    fn pam_prompt(
        handle: *mut c_void,
        style: c_int,
        response: *mut *mut c_char,
        format: *const c_char,
        ...
    ) -> c_int;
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
    flags: c_int,
    argc: c_int,
    argv: *const *const c_char,
) -> c_int {
    std::panic::catch_unwind(|| {
        if handle.is_null() || !(0..=2).contains(&argc) || (argc > 0 && argv.is_null()) {
            return PAM_SYSTEM_ERR;
        }
        let mut budget = None;
        let mut text = None;
        for i in 0..argc as usize {
            let arg = unsafe { *argv.add(i) };
            if arg.is_null() {
                return PAM_SYSTEM_ERR;
            }
            let Ok(arg) = unsafe { CStr::from_ptr(arg) }.to_str() else {
                return PAM_SYSTEM_ERR;
            };
            if let Some(duration) = timeout(arg)
                && budget.is_none()
            {
                budget = Some(duration);
            } else if let Some(value) = arg.strip_prefix("text=")
                && text.is_none()
                && !value.trim().is_empty()
                && value.len() <= 160
                && !value.contains(char::is_control)
            {
                text = CString::new(value).ok();
            } else {
                return PAM_SYSTEM_ERR;
            }
        }
        let budget = budget.unwrap_or(Duration::from_secs(3));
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
        let progress = |event| {
            if flags & PAM_SILENT == 0
                && event == super::Progress::Camera
                && let Some(message) = &text
            {
                unsafe {
                    pam_prompt(
                        handle,
                        PAM_TEXT_INFO,
                        ptr::null_mut(),
                        c"%s".as_ptr(),
                        message.as_ptr(),
                    );
                }
            }
        };
        match super::verify(name, budget, progress) {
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
