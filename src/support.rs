//! What the system buttercandy runs on can do.
//!
//! One build serves every version of a system that buttercandy runs on, so
//! a feature that needs a newer version than the oldest is not left out of
//! the build. It is checked here, at run time. Where the system lacks it,
//! the interface shows the feature dimmed with what it needs, and the code
//! behind it refuses in the same words instead of calling into a system
//! that is not there.
//!
//! A new feature of this kind needs a field in [`Support`], its check in
//! [`Support::detect`], its requirement in [`Support::oldest`], and a guard
//! where it starts. On macOS the framework it calls into must also be
//! weakly linked (build.rs), or the program would not start at all on a
//! system where what it calls is missing.

/// The features some of the systems buttercandy runs on lack. Each is `Ok`
/// where this system has it, or names what it needs, as words to follow
/// "needs": "macOS 14.6 or newer".
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Support {
    /// Capturing what the system is playing.
    pub system_audio: Result<(), &'static str>,
}

/// cpal records an output device through a Core Audio process tap. Taps
/// arrived in macOS 14.2, and cpal records through them from 14.6.
const SYSTEM_AUDIO_MACOS: &str = "macOS 14.6 or newer";

impl Support {
    /// What this system can do. Cheap, and the same for the whole run.
    pub fn detect() -> Support {
        Support {
            system_audio: system_audio(),
        }
    }

    /// What the oldest system buttercandy runs on can do, which is least:
    /// for drawing the interface as it looks there (`--oldest`).
    pub fn oldest() -> Support {
        Support {
            system_audio: Err(SYSTEM_AUDIO_MACOS),
        }
    }
}

fn system_audio() -> Result<(), &'static str> {
    #[cfg(target_os = "macos")]
    {
        if !objc2::available!(macos = 14.6) {
            return Err(SYSTEM_AUDIO_MACOS);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The systems the tests run on, here and in CI, all capture system
    /// audio. A check that refused one of them would switch the feature off
    /// for nearly everyone.
    #[test]
    fn current_systems_capture_system_audio() {
        assert_eq!(Support::detect().system_audio, Ok(()));
    }

    #[test]
    fn the_oldest_system_lacks_system_audio() {
        assert_eq!(Support::oldest().system_audio, Err("macOS 14.6 or newer"));
    }
}
