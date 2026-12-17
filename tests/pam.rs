use std::{
    ffi::{CString, c_char, c_int, c_void},
    fs, ptr,
};

#[repr(C)]
struct Conversation {
    callback: extern "C" fn(c_int, *mut *const c_void, *mut *mut c_void, *mut c_void) -> c_int,
    data: *mut c_void,
}

#[link(name = "pam")]
unsafe extern "C" {
    fn pam_start_confdir(
        service: *const c_char,
        user: *const c_char,
        conv: *const Conversation,
        dir: *const c_char,
        handle: *mut *mut c_void,
    ) -> c_int;
    fn pam_authenticate(handle: *mut c_void, flags: c_int) -> c_int;
    fn pam_set_item(handle: *mut c_void, item: c_int, value: *const c_void) -> c_int;
    fn pam_end(handle: *mut c_void, status: c_int) -> c_int;
}

extern "C" fn reject_prompt(
    _: c_int,
    _: *mut *const c_void,
    _: *mut *mut c_void,
    _: *mut c_void,
) -> c_int {
    19
}

fn authenticate(user: &str, args: &str, remote: bool) -> i32 {
    let module =
        std::path::Path::new(env!("CARGO_BIN_EXE_faced-test")).with_file_name("libpam_faced.so");
    assert!(module.is_file(), "{}", module.display());
    let dir = nix::unistd::mkdtemp(&std::env::temp_dir().join("pam-faced-XXXXXX")).unwrap();
    fs::write(
        dir.join("face-test"),
        format!("auth required {} {args}\n", module.display()),
    )
    .unwrap();
    let path = CString::new(dir.as_os_str().as_encoded_bytes()).unwrap();
    let name = CString::new(user).unwrap();
    let mut handle = ptr::null_mut();
    let conv = Conversation {
        callback: reject_prompt,
        data: ptr::null_mut(),
    };
    let result = unsafe {
        assert_eq!(
            pam_start_confdir(
                c"face-test".as_ptr(),
                name.as_ptr(),
                &conv,
                path.as_ptr(),
                &mut handle
            ),
            0
        );
        if remote {
            assert_eq!(pam_set_item(handle, 4, c"remote".as_ptr().cast()), 0)
        }
        let status = pam_authenticate(handle, 0);
        assert_eq!(pam_end(handle, status), 0);
        status
    };
    fs::remove_dir_all(dir).unwrap();
    result
}

#[test]
fn isolated_linux_pam() {
    assert_eq!(authenticate("root", "", false), 9);
    assert_eq!(authenticate("test", "timeout=3", true), 7);
    for args in [
        "[text=Looking for your face...]",
        "timeout=3 text=Scanning",
        "text=Scanning timeout=1",
    ] {
        assert_eq!(authenticate("root", args, false), 9);
    }
    for args in [
        "text=",
        "[text=  ]",
        "text=a text=b",
        "timeout=1 timeout=2 text=Checking",
        &format!("text={}", "x".repeat(161)),
        "timeout=0",
        "timeout=11",
        "timeout=bad",
        "timeout=1 timeout=2",
        "unknown",
    ] {
        assert_eq!(authenticate("root", args, false), 4);
    }
}

#[test]
#[ignore = "Requires a local enrolled user and an IR camera"]
fn live_scan() {
    let account = nix::unistd::User::from_uid(nix::unistd::getuid())
        .unwrap()
        .unwrap();
    let start = std::time::Instant::now();
    let status = authenticate(&account.name, "timeout=3", false);
    eprintln!("PAM status {status} in {:?}", start.elapsed());
    assert_eq!(status, 0);
}
