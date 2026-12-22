//! The system's volume on Windows: the volume of the default playback
//! device's endpoint. It is the volume the taskbar's slider and the
//! keyboard's volume keys show and set.

use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::{IMMDevice, IMMDeviceEnumerator, MMDeviceEnumerator, eConsole, eRender};
use windows::Win32::System::Com::{
    CLSCTX_ALL, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoCreateInstance, CoInitializeEx, CoTaskMemFree,
};

use super::{Level, Output, Unavailable};

const NO_DEVICE: Unavailable = "No sound output found";
const NO_VOLUME: Unavailable = "This sound output has no volume control";

/// The list of sound devices, from which the default one is taken afresh
/// each time: it changes when headphones are plugged in or another output
/// is picked.
pub struct Endpoint {
    devices: IMMDeviceEnumerator,
}

impl Endpoint {
    fn default_output(&self) -> Result<IMMDevice, Unavailable> {
        // SAFETY: a plain COM call on an interface this thread created; the
        // result is an owned interface, released when dropped.
        unsafe { self.devices.GetDefaultAudioEndpoint(eRender, eConsole) }.map_err(|_| NO_DEVICE)
    }

    fn volume(&self) -> Result<IAudioEndpointVolume, Unavailable> {
        // SAFETY: as above.
        unsafe {
            self.default_output()?
                .Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None)
        }
        .map_err(|_| NO_VOLUME)
    }
}

impl Output for Endpoint {
    fn open() -> Result<Self, Unavailable> {
        // SAFETY: COM is set up for this thread before anything else is
        // asked of it. The thread is the volume's own and keeps COM until
        // it ends. "Already set up" is as good as done.
        // (Not `COINIT_MULTITHREADED`: with that on any thread of a program,
        // cpal may not get the default output open again once a sound device
        // has gone: https://github.com/RustAudio/cpal/issues/1402.)
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE);
            let devices = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).map_err(|e| {
                log::debug!("system volume: {e}");
                NO_DEVICE
            })?;
            Ok(Endpoint { devices })
        }
    }

    fn level(&mut self) -> Result<Level, Unavailable> {
        let volume = self.volume()?;
        // SAFETY: plain COM calls on an interface held for their length.
        unsafe {
            Ok(Level {
                volume: volume
                    .GetMasterVolumeLevelScalar()
                    .map_err(|_| NO_VOLUME)?
                    .clamp(0.0, 1.0),
                muted: volume.GetMute().map_err(|_| NO_VOLUME)?.as_bool(),
                can_mute: true,
            })
        }
    }

    fn set_volume(&mut self, level: f32) -> Result<(), Unavailable> {
        let volume = self.volume()?;
        // SAFETY: as above; a null context names no one as the change's author.
        unsafe {
            volume
                .SetMasterVolumeLevelScalar(level.clamp(0.0, 1.0), std::ptr::null())
                .map_err(|_| NO_VOLUME)
        }
    }

    fn set_muted(&mut self, muted: bool) -> Result<(), Unavailable> {
        let volume = self.volume()?;
        // SAFETY: as above.
        unsafe { volume.SetMute(muted, std::ptr::null()).map_err(|_| NO_VOLUME) }
    }

    fn id(&mut self) -> Option<String> {
        let output = self.default_output().ok()?;
        // SAFETY: as above; the text is ours to free, once it is read. (cpal
        // does not free it, and this is asked several times a second.)
        unsafe {
            let id = output.GetId().ok()?;
            let text = id.to_string().ok();
            CoTaskMemFree(Some(id.as_ptr().cast()));
            text
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::output_host;
    use cpal::traits::{DeviceTrait, HostTrait};

    /// Whatever this machine's output is (a build machine may have none),
    /// asking must answer one way or the other, and an answer must be in
    /// range. Nothing is changed.
    #[test]
    fn asking_this_machine_answers() {
        // The output is told by the id that what is captured is told by.
        let id = Endpoint::open().ok().and_then(|mut endpoint| endpoint.id());
        println!("its id: {id:?}");
        let cpals = output_host().default_output_device().and_then(|d| d.id().ok());
        assert_eq!(id.as_deref(), cpals.as_ref().map(|id| id.id()));
        match Endpoint::open().and_then(|mut endpoint| endpoint.level()) {
            Ok(level) => {
                println!("the default output here: {level:?}");
                assert!((0.0..=1.0).contains(&level.volume));
            }
            Err(why) => {
                println!("the default output here: {why}");
                assert!(why == NO_DEVICE || why == NO_VOLUME);
            }
        }
    }

    /// Windows takes a volume and a mute from here, as written. What it is
    /// sent is what the output is set to already, so nothing is heard to
    /// change. By hand: `cargo test this_machine -- --ignored`.
    #[test]
    #[ignore = "writes to the sound output of the machine it runs on"]
    fn this_machine_takes_back_what_it_has() {
        let mut endpoint = Endpoint::open().unwrap();
        let was = endpoint.level().unwrap();
        endpoint.set_volume(was.volume).unwrap();
        endpoint.set_muted(was.muted).unwrap();
        let now = endpoint.level().unwrap();
        println!("was {was:?}, now {now:?}");
        assert!((now.volume - was.volume).abs() < 0.005);
        assert_eq!(now.muted, was.muted);
    }

    /// Windows does as it is told: the output is turned a little up or down
    /// and muted the other way, read back, and put back as it was. It is
    /// heard if the machine is playing. By hand:
    /// `set BUTTERCANDY_TEST_MOVE=1`, then `cargo test this_machine -- --ignored`.
    #[test]
    #[ignore = "changes the volume of the machine it runs on, for a moment"]
    fn this_machine_moves_and_goes_back() {
        if std::env::var("BUTTERCANDY_TEST_MOVE").is_err() {
            println!("BUTTERCANDY_TEST_MOVE is not set: nothing done");
            return;
        }
        let mut endpoint = Endpoint::open().unwrap();
        let was = endpoint.level().unwrap();
        let to = if was.volume > 0.5 {
            was.volume - 0.1
        } else {
            was.volume + 0.1
        };
        let moved = endpoint.set_volume(to).and_then(|()| endpoint.level());
        let muted = endpoint.set_muted(!was.muted).and_then(|()| endpoint.level());
        // Back as it was, whatever came of that.
        endpoint.set_volume(was.volume).unwrap();
        endpoint.set_muted(was.muted).unwrap();
        let now = endpoint.level().unwrap();
        println!("was {was:?}, to {to}: {moved:?}, then {muted:?}, back to {now:?}");
        assert!((now.volume - was.volume).abs() < 0.005);
        assert_eq!(now.muted, was.muted);
        assert!((moved.unwrap().volume - to).abs() < 0.02);
        assert_eq!(muted.unwrap().muted, !was.muted);
    }
}
