//! Ask Windows who sits here: the PIN, finger or face of Windows Hello.
//! Mikuda hears only yes or no.

use windows::{
    Security::Credentials::UI::{
        UserConsentVerificationResult as Said, UserConsentVerifier, UserConsentVerifierAvailability,
    },
    Win32::{Foundation::HWND, System::WinRT::IUserConsentVerifierInterop},
    core::{HSTRING, Interface, Result as Done, factory},
};
use windows_sys::Win32::UI::WindowsAndMessaging::GetForegroundWindow;

const SET_UP: &str = "Windows has no PIN for you yet. Set one in Windows Settings, Accounts, \
     Sign-in options, then try again.";

/// Ask in front of the window the user is in. `_like` is the same question
/// without a window, and names what comes back.
fn ask<T: Interface>(_like: impl Fn(&HSTRING) -> Done<T>, why: &HSTRING) -> Done<T> {
    let verifier = factory::<UserConsentVerifier, IUserConsentVerifierInterop>()?;
    // SAFETY: the window is only the one the question stands in front of.
    unsafe { verifier.RequestVerificationForWindowAsync(HWND(GetForegroundWindow()), why) }
}

pub fn is_it_you(why: &str) -> Result<(), String> {
    let ready = UserConsentVerifier::CheckAvailabilityAsync().and_then(|asked| asked.join());
    if ready != Ok(UserConsentVerifierAvailability::Available) {
        return Err(SET_UP.into());
    }
    let why = HSTRING::from(why);
    let said = ask(UserConsentVerifier::RequestVerificationAsync, &why);
    match said.and_then(|asked| asked.join()) {
        Ok(Said::Verified) => Ok(()),
        _ => Err("Your PIN, finger or face was not given, so nothing was opened.".into()),
    }
}
