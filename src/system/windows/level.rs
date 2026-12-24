//! The sound of the computer and its battery.
use windows::{
    Win32::{
        Media::Audio::{
            Endpoints::IAudioEndpointVolume, IMMDeviceEnumerator, MMDeviceEnumerator, eConsole,
            eRender,
        },
        System::Com::{CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx},
    },
    core::Result as Done,
};
use windows_sys::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};

use crate::system::Volume;

pub fn volume(to: Volume) -> Option<u8> {
    // SAFETY: COM is started on this thread before it is used on it; plain
    // calls on live COM objects.
    let change = || -> Done<u8> {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let devices: IMMDeviceEnumerator =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
            let device = devices.GetDefaultAudioEndpoint(eRender, eConsole)?;
            let sound: IAudioEndpointVolume = device.Activate(CLSCTX_ALL, None)?;
            let now = (sound.GetMasterVolumeLevelScalar()? * 100.0).round() as u8;
            let (level, silent) = to.from(now);
            sound.SetMasterVolumeLevelScalar(f32::from(level) / 100.0, std::ptr::null())?;
            if let Some(silent) = silent {
                sound.SetMute(silent, std::ptr::null())?;
            }
            Ok(level)
        }
    };
    change().ok()
}

pub fn battery() -> Option<(u8, bool)> {
    let mut now = SYSTEM_POWER_STATUS::default();
    // SAFETY: fills the structure passed to it.
    let told = unsafe { GetSystemPowerStatus(&mut now) } != 0;
    // 128: no battery. 255: not known. 8: it charges.
    (told && now.BatteryLifePercent <= 100 && now.BatteryFlag & 128 == 0)
        .then_some((now.BatteryLifePercent, now.BatteryFlag & 8 != 0))
}
