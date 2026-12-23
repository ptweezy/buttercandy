//! The system's volume on macOS: the volume of the default output device,
//! as Core Audio has it. It is the volume the menu bar's slider and the
//! keyboard's volume keys show and set.
//!
//! An output with no volume of its own (a display over HDMI, some
//! interfaces) has none here either, as in the menu bar, where its slider
//! is greyed out.

use std::ffi::c_void;
use std::ptr::NonNull;

use objc2_core_audio::{
    AudioObjectGetPropertyData, AudioObjectHasProperty, AudioObjectID, AudioObjectIsPropertySettable,
    AudioObjectPropertyAddress, AudioObjectPropertyScope, AudioObjectPropertySelector, AudioObjectSetPropertyData,
    kAudioDevicePropertyMute, kAudioDevicePropertyTransportType, kAudioDeviceTransportTypeVirtual,
    kAudioHardwarePropertyDefaultOutputDevice, kAudioObjectPropertyElementMain, kAudioObjectPropertyScopeGlobal,
    kAudioObjectPropertyScopeOutput, kAudioObjectSystemObject,
};

use super::{Level, Output, Unavailable};
use crate::audio::{listen::output_id, output_host};

const NO_DEVICE: Unavailable = "No sound output found";
const NO_VOLUME: Unavailable = "This sound output has no volume control";

/// `kAudioHardwareServiceDeviceProperty_VirtualMainVolume` ('vmvc'): one
/// volume for the whole device, 0..1 on the scale the system's slider
/// uses, whichever of its channels carry the real controls. It is declared
/// in AudioToolbox, and answered by the device like any other property.
const VIRTUAL_MAIN_VOLUME: AudioObjectPropertySelector = u32::from_be_bytes(*b"vmvc");

/// No device.
const UNKNOWN: AudioObjectID = 0;

/// The default output device. It is looked up afresh each time, since it
/// changes when headphones are plugged in or another output is picked.
pub struct Device;

fn address(selector: AudioObjectPropertySelector, scope: AudioObjectPropertyScope) -> AudioObjectPropertyAddress {
    AudioObjectPropertyAddress {
        mSelector: selector,
        mScope: scope,
        mElement: kAudioObjectPropertyElementMain,
    }
}

/// Read a property that is one plain value.
fn get<T: Copy + Default>(object: AudioObjectID, mut address: AudioObjectPropertyAddress) -> Option<T> {
    let mut value = T::default();
    let mut size = size_of::<T>() as u32;
    // SAFETY: `address`, `size` and `value` are live for the call, and
    // `size` is the room `value` has, which Core Audio does not write past.
    let status = unsafe {
        AudioObjectGetPropertyData(
            object,
            NonNull::from(&mut address),
            0,
            std::ptr::null(),
            NonNull::from(&mut size),
            NonNull::from(&mut value).cast::<c_void>(),
        )
    };
    (status == 0 && size as usize == size_of::<T>()).then_some(value)
}

/// Set a property that is one plain value.
fn set<T: Copy>(object: AudioObjectID, mut address: AudioObjectPropertyAddress, mut value: T) -> bool {
    // SAFETY: `address` and `value` are live for the call, and the size
    // given is `value`'s.
    let status = unsafe {
        AudioObjectSetPropertyData(
            object,
            NonNull::from(&mut address),
            0,
            std::ptr::null(),
            size_of::<T>() as u32,
            NonNull::from(&mut value).cast::<c_void>(),
        )
    };
    status == 0
}

/// Whether the object has the property and lets it be set.
fn settable(object: AudioObjectID, mut address: AudioObjectPropertyAddress) -> bool {
    let mut settable = 0u8;
    // SAFETY: `address` and `settable` are live for both calls.
    unsafe {
        AudioObjectHasProperty(object, NonNull::from(&mut address))
            && AudioObjectIsPropertySettable(object, NonNull::from(&mut address), NonNull::from(&mut settable)) == 0
            && settable != 0
    }
}

fn default_output() -> Result<AudioObjectID, Unavailable> {
    let system = kAudioObjectSystemObject as AudioObjectID;
    let all = address(
        kAudioHardwarePropertyDefaultOutputDevice,
        kAudioObjectPropertyScopeGlobal,
    );
    get::<AudioObjectID>(system, all)
        .filter(|device| *device != UNKNOWN)
        .ok_or(NO_DEVICE)
}

/// Whether the default output device exists in software only, as those do
/// that hand what they are played to other programs.
pub fn output_is_virtual() -> bool {
    let transport = address(kAudioDevicePropertyTransportType, kAudioObjectPropertyScopeGlobal);
    default_output().is_ok_and(|device| get(device, transport) == Some(kAudioDeviceTransportTypeVirtual))
}

fn volume_of() -> AudioObjectPropertyAddress {
    address(VIRTUAL_MAIN_VOLUME, kAudioObjectPropertyScopeOutput)
}

fn mute_of() -> AudioObjectPropertyAddress {
    address(kAudioDevicePropertyMute, kAudioObjectPropertyScopeOutput)
}

impl Output for Device {
    fn open() -> Result<Self, Unavailable> {
        Ok(Device)
    }

    fn level(&mut self) -> Result<Level, Unavailable> {
        let device = default_output()?;
        if !settable(device, volume_of()) {
            return Err(NO_VOLUME);
        }
        let volume = get::<f32>(device, volume_of()).ok_or(NO_VOLUME)?;
        let can_mute = settable(device, mute_of());
        let muted = can_mute && get::<u32>(device, mute_of()).is_some_and(|m| m != 0);
        Ok(Level {
            volume: volume.clamp(0.0, 1.0),
            muted,
            can_mute,
        })
    }

    fn set_volume(&mut self, volume: f32) -> Result<(), Unavailable> {
        let device = default_output()?;
        if set(device, volume_of(), volume.clamp(0.0, 1.0)) {
            Ok(())
        } else {
            Err(NO_VOLUME)
        }
    }

    fn set_muted(&mut self, muted: bool) -> Result<(), Unavailable> {
        let device = default_output()?;
        if set(device, mute_of(), u32::from(muted)) {
            Ok(())
        } else {
            Err(NO_VOLUME)
        }
    }

    fn id(&mut self) -> Option<String> {
        output_id(&output_host())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_selector_is_the_four_letters() {
        assert_eq!(VIRTUAL_MAIN_VOLUME, 0x766d_7663);
    }

    /// Whatever this Mac's output is, asking must answer one way or the
    /// other, and an answer must be in range. Nothing is changed.
    #[test]
    fn asking_this_mac_answers() {
        match Device.level() {
            Ok(level) => {
                println!("the default output here: {level:?}");
                assert!((0.0..=1.0).contains(&level.volume));
            }
            Err(why) => {
                println!("the default output here: {why}");
                assert!(why == NO_DEVICE || why == NO_VOLUME);
            }
        }
        println!("its id: {:?}, virtual: {}", Device.id(), output_is_virtual());
        assert_eq!(Device.id().is_some(), default_output().is_ok());
    }

    /// Core Audio takes a volume and a mute from here, as written. What it
    /// is sent is what the output is set to already, so nothing is heard
    /// to change. By hand: `cargo test this_mac -- --ignored`.
    #[test]
    #[ignore = "writes to the sound output of the Mac it runs on"]
    fn this_mac_takes_back_what_it_has() {
        let was = Device.level().unwrap();
        Device.set_volume(was.volume).unwrap();
        if was.can_mute {
            Device.set_muted(was.muted).unwrap();
        }
        let now = Device.level().unwrap();
        println!("was {was:?}, now {now:?}");
        assert!((now.volume - was.volume).abs() < 0.005);
        assert_eq!(now.muted, was.muted);
    }

    /// Core Audio does as it is told: the output is turned a little up or
    /// down and muted the other way, read back, and put back as it was. It
    /// is heard if the Mac is playing. By hand:
    /// `BUTTERCANDY_TEST_MOVE=1 cargo test this_mac -- --ignored`.
    #[test]
    #[ignore = "changes the volume of the Mac it runs on, for a moment"]
    fn this_mac_moves_and_goes_back() {
        if std::env::var("BUTTERCANDY_TEST_MOVE").is_err() {
            println!("BUTTERCANDY_TEST_MOVE is not set: nothing done");
            return;
        }
        let was = Device.level().unwrap();
        let to = if was.volume > 0.5 {
            was.volume - 0.1
        } else {
            was.volume + 0.1
        };
        let moved = Device.set_volume(to).and_then(|()| Device.level());
        let muted = if was.can_mute {
            Device.set_muted(!was.muted).and_then(|()| Device.level())
        } else {
            moved
        };
        // Back as it was, whatever came of that.
        Device.set_volume(was.volume).unwrap();
        if was.can_mute {
            Device.set_muted(was.muted).unwrap();
        }
        let now = Device.level().unwrap();
        println!("was {was:?}, to {to}: {moved:?}, then {muted:?}, back to {now:?}");
        assert!((now.volume - was.volume).abs() < 0.005);
        assert_eq!(now.muted, was.muted);
        // An output with a few steps lands on the nearest.
        assert!((moved.unwrap().volume - to).abs() < 0.07);
        assert_eq!(muted.unwrap().muted, was.can_mute && !was.muted);
    }
}
