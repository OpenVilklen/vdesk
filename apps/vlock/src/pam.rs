//! Password check through PAM.
use std::ffi::{CStr, CString};
use std::os::raw::{c_char, c_int, c_void};

#[repr(C)]
struct Message { style: c_int, text: *const c_char }
#[repr(C)]
struct Response { text: *mut c_char, code: c_int }
#[repr(C)]
struct Conv {
    conv: extern "C" fn(c_int, *mut *const Message, *mut *mut Response, *mut c_void) -> c_int,
    data: *mut c_void,
}

extern "C" {
    fn pam_start(service: *const c_char, user: *const c_char, conv: *const Conv, h: *mut *mut c_void) -> c_int;
    fn pam_authenticate(h: *mut c_void, flags: c_int) -> c_int;
    fn pam_acct_mgmt(h: *mut c_void, flags: c_int) -> c_int;
    fn pam_end(h: *mut c_void, status: c_int) -> c_int;
    fn calloc(n: usize, size: usize) -> *mut c_void;
    fn strdup(s: *const c_char) -> *mut c_char;
}

const SUCCESS: c_int = 0;
const BUF_ERR: c_int = 5;
const CONV_ERR: c_int = 19;
const PROMPT_ECHO_OFF: c_int = 1;

extern "C" fn converse(n: c_int, msg: *mut *const Message, out: *mut *mut Response, data: *mut c_void) -> c_int {
    if n <= 0 || n > 32 {
        return CONV_ERR;
    }
    // SAFETY: PAM passes n messages; it frees the calloc'd replies itself.
    unsafe {
        let replies = calloc(n as usize, std::mem::size_of::<Response>()) as *mut Response;
        if replies.is_null() {
            return BUF_ERR;
        }
        for i in 0..n as usize {
            if (**msg.add(i)).style == PROMPT_ECHO_OFF {
                (*replies.add(i)).text = strdup(data as *const c_char);
            }
        }
        *out = replies;
    }
    SUCCESS
}

pub fn check(user: &str, password: &str) -> bool {
    let (Ok(user), Ok(password)) = (CString::new(user), CString::new(password)) else { return false };
    let service: &CStr = c"vlock";
    let conv = Conv { conv: converse, data: password.as_ptr() as *mut c_void };
    let mut h = std::ptr::null_mut();
    // SAFETY: all strings outlive the PAM handle, which is closed below.
    unsafe {
        if pam_start(service.as_ptr(), user.as_ptr(), &conv, &mut h) != SUCCESS {
            return false;
        }
        let mut r = pam_authenticate(h, 0);
        if r == SUCCESS {
            r = pam_acct_mgmt(h, 0);
        }
        pam_end(h, r);
        r == SUCCESS
    }
}
