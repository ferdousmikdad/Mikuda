//! Ask macOS who sits here: Touch ID, or the password of the Mac. Mikuda
//! hears only yes or no.

use std::{sync::mpsc, time::Duration};

use block2::RcBlock;
use objc2::{
    class, msg_send,
    rc::Retained,
    runtime::{AnyObject, Bool},
};
use objc2_foundation::{NSError, NSString};

#[link(name = "LocalAuthentication", kind = "framework")]
unsafe extern "C" {}

/// LAPolicyDeviceOwnerAuthentication: the finger, or the password.
const OWNER: isize = 2;
const NO_PASSWORD: isize = -5;
const WAIT: Duration = Duration::from_secs(120);

pub fn is_it_you(why: &str) -> Result<(), String> {
    let why = NSString::from_str(why);
    let (said, hears) = mpsc::channel();
    let answered = RcBlock::new(move |yes: Bool, error: *mut NSError| {
        // SAFETY: macOS gives an error that lives during this call, or none.
        let code = unsafe { error.as_ref() }.map_or(0, NSError::code);
        let _ = said.send((yes.as_bool(), code));
    });
    // SAFETY: a new context, used here only, with the arguments these
    // messages are made for. macOS keeps its own copy of the block.
    let context: Retained<AnyObject> = unsafe { msg_send![class!(LAContext), new] };
    unsafe {
        let _: () = msg_send![
            &*context,
            evaluatePolicy: OWNER,
            localizedReason: &*why,
            reply: &*answered
        ];
    }
    let heard = hears.recv_timeout(WAIT);
    if heard.is_err() {
        // SAFETY: closes the question that is still open.
        unsafe {
            let _: () = msg_send![&*context, invalidate];
        }
    }
    match heard {
        Ok((true, _)) => Ok(()),
        Ok((false, NO_PASSWORD)) => {
            Err("This Mac has no password. Set one in System Settings first.".into())
        }
        _ => Err("Your password or finger was not given, so nothing was opened.".into()),
    }
}
