//! The system's volume on Linux: the volume of the sound server's default
//! sink, asked for and set in PulseAudio's protocol, which PipeWire speaks
//! too. It is the volume the desktop's own slider shows and sets.

use std::ffi::{CStr, CString};
use std::io::{BufReader, Cursor, Read};
use std::os::unix::net::UnixStream;
use std::time::Duration;

use pulseaudio::protocol::{
    self, AuthParams, AuthReply, ChannelVolume, Command, CommandReply, DEFAULT_SINK, DESCRIPTOR_SIZE, GetSinkInfo,
    MAX_VERSION, Prop, Props, ProtocolError, SetClientNameReply, SetDeviceMuteParams, SetDeviceVolumeParams, SinkInfo,
    Volume,
};

use super::{Level, Output, Unavailable};

const NO_SERVER: Unavailable = "System volume needs PulseAudio or PipeWire";
const NO_SINK: Unavailable = "No sound output found";

/// How long the server gets to answer. It answers in well under a
/// millisecond; this only keeps a stuck one from holding the thread.
const PATIENCE: Duration = Duration::from_secs(2);
/// The longest answer worth reading. A sink's description runs to a few
/// kilobytes.
const LONGEST: u32 = 1 << 20;

/// A tag struct opens every control message: a `u32` command, then a `u32`
/// sequence number, each behind this type tag.
const TAG_U32: u8 = b'L';
const COMMAND_ERROR: u32 = 0;
const COMMAND_REPLY: u32 = 2;

/// A connection to the sound server, for one of its sinks: the default
/// one, whichever that is at the time, by the name the protocol has for it.
pub struct Sink {
    stream: BufReader<UnixStream>,
    version: u16,
    seq: u32,
    name: CString,
    /// The sink's own name, by the server's last answer about it.
    own: Option<String>,
}

impl Sink {
    /// Speak to the server on `stream`, about its sink `name`: say who is
    /// asking, and settle the protocol version.
    fn greet(stream: UnixStream, name: &CStr) -> Result<Self, ProtocolError> {
        stream.set_read_timeout(Some(PATIENCE))?;
        stream.set_write_timeout(Some(PATIENCE))?;
        let mut sink = Sink {
            stream: BufReader::new(stream),
            version: MAX_VERSION,
            seq: 0,
            name: name.to_owned(),
            own: None,
        };
        let cookie = pulseaudio::cookie_path_from_env()
            .and_then(|path| std::fs::read(path).ok())
            .unwrap_or_default();
        let auth: AuthReply = sink.ask(Command::Auth(AuthParams {
            version: MAX_VERSION,
            supports_shm: false,
            supports_memfd: false,
            cookie,
        }))?;
        sink.version = MAX_VERSION.min(auth.version);
        let mut props = Props::new();
        props.set(Prop::ApplicationName, c"buttercandy");
        let _: SetClientNameReply = sink.ask(Command::SetClientName(props))?;
        Ok(sink)
    }

    fn send(&mut self, command: &Command) -> Result<u32, ProtocolError> {
        let seq = self.seq;
        self.seq = self.seq.wrapping_add(1);
        protocol::write_command_message(self.stream.get_mut(), seq, command, self.version)?;
        Ok(seq)
    }

    /// The server's answer to request `seq`, whole, as it came. Anything
    /// else the server has to say meanwhile is passed over.
    fn answer(&mut self, seq: u32) -> Result<Cursor<Vec<u8>>, ProtocolError> {
        loop {
            let desc = protocol::read_descriptor(&mut self.stream)?;
            if desc.length > LONGEST {
                return Err(ProtocolError::Invalid(format!("a message of {} bytes", desc.length)));
            }
            let mut message = vec![0; DESCRIPTOR_SIZE + desc.length as usize];
            self.stream.read_exact(&mut message[DESCRIPTOR_SIZE..])?;
            let body = &message[DESCRIPTOR_SIZE..];
            // A control message is on channel -1; the rest is sound.
            if desc.channel != u32::MAX || body.len() < 10 || body[0] != TAG_U32 || body[5] != TAG_U32 {
                continue;
            }
            let command = u32::from_be_bytes([body[1], body[2], body[3], body[4]]);
            let about = u32::from_be_bytes([body[6], body[7], body[8], body[9]]);
            if (command == COMMAND_REPLY || command == COMMAND_ERROR) && about == seq {
                let mut head = [0; DESCRIPTOR_SIZE];
                protocol::encode_descriptor(&mut head, &desc);
                message[..DESCRIPTOR_SIZE].copy_from_slice(&head);
                return Ok(Cursor::new(message));
            }
        }
    }

    /// Send a request and read what it is answered with.
    fn ask<T: CommandReply>(&mut self, command: Command) -> Result<T, ProtocolError> {
        let seq = self.send(&command)?;
        let mut answer = self.answer(seq)?;
        Ok(protocol::read_reply_message(&mut answer, self.version)?.1)
    }

    /// Send a request that is answered with a bare acknowledgement.
    fn tell(&mut self, command: Command) -> Result<(), ProtocolError> {
        let seq = self.send(&command)?;
        let mut answer = self.answer(seq)?;
        protocol::read_ack_message(&mut answer)?;
        Ok(())
    }

    fn info(&mut self) -> Result<SinkInfo, ProtocolError> {
        self.own = None;
        let info: SinkInfo = self.ask(Command::GetSinkInfo(GetSinkInfo {
            index: None,
            name: Some(self.name.clone()),
        }))?;
        self.own = Some(info.name.to_string_lossy().into_owned());
        Ok(info)
    }

    /// Set every channel's volume, as given.
    fn set_channels(&mut self, volume: ChannelVolume) -> Result<(), ProtocolError> {
        self.tell(Command::SetSinkVolume(SetDeviceVolumeParams {
            device_index: None,
            device_name: Some(self.name.clone()),
            volume,
        }))
    }

    fn mute(&mut self, muted: bool) -> Result<(), ProtocolError> {
        self.tell(Command::SetSinkMute(SetDeviceMuteParams {
            device_index: None,
            device_name: Some(self.name.clone()),
            mute: muted,
        }))
    }
}

/// The loudest channel is the sink's volume, as the desktop's slider has it.
fn loudest(volume: &ChannelVolume) -> u32 {
    volume.channels().iter().map(Volume::as_u32).max().unwrap_or(0)
}

/// `current` with its loudest channel at `target` and the others in step,
/// so that the balance between left and right stays as it was set.
fn scaled(current: &ChannelVolume, target: u32) -> ChannelVolume {
    let top = loudest(current);
    let mut out = ChannelVolume::empty();
    for channel in current.channels() {
        let raw = if top == 0 {
            target
        } else {
            ((channel.as_u32() as u64 * target as u64 + top as u64 / 2) / top as u64) as u32
        };
        out.push(Volume::from_u32_clamped(raw));
    }
    out
}

fn norm() -> f32 {
    Volume::NORM.as_u32() as f32
}

impl Output for Sink {
    fn open() -> Result<Self, Unavailable> {
        let path = pulseaudio::socket_path_from_env().ok_or(NO_SERVER)?;
        let stream = UnixStream::connect(path).map_err(|_| NO_SERVER)?;
        Sink::greet(stream, DEFAULT_SINK).map_err(|e| {
            log::debug!("system volume: {e}");
            NO_SERVER
        })
    }

    fn level(&mut self) -> Result<Level, Unavailable> {
        let info = self.info().map_err(unavailable)?;
        Ok(Level {
            // The server lets a sink be turned up past full; the slider
            // then stands at its end.
            volume: (loudest(&info.cvolume) as f32 / norm()).min(1.0),
            muted: info.muted,
            can_mute: true,
        })
    }

    fn set_volume(&mut self, volume: f32) -> Result<(), Unavailable> {
        let info = self.info().map_err(unavailable)?;
        let target = (volume.clamp(0.0, 1.0) * norm()).round() as u32;
        self.set_channels(scaled(&info.cvolume, target)).map_err(unavailable)
    }

    fn set_muted(&mut self, muted: bool) -> Result<(), Unavailable> {
        self.mute(muted).map_err(unavailable)
    }

    fn id(&mut self) -> Option<String> {
        self.own.clone()
    }
}

/// Why a request failed, as far as it can be told apart: the server said
/// no (there is no sink to speak of), or it is not there to say anything.
fn unavailable(e: ProtocolError) -> Unavailable {
    log::debug!("system volume: {e}");
    match e {
        ProtocolError::ServerError(_) => NO_SINK,
        _ => NO_SERVER,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pulseaudio::protocol::{PulseError, SubscriptionEvent, SubscriptionEventFacility, SubscriptionEventType};
    use std::sync::{Arc, Mutex};

    /// What the pretend server's one sink is set to.
    struct Desk {
        volume: ChannelVolume,
        muted: bool,
        /// Whether there is a sink at all.
        sink: bool,
        /// How many times the volume was set.
        writes: u32,
    }

    fn volumes(raw: &[u32]) -> ChannelVolume {
        let mut v = ChannelVolume::empty();
        for r in raw {
            v.push(Volume::from_u32_clamped(*r));
        }
        v
    }

    /// A sound server for one client, in this process: it answers the few
    /// requests the volume needs, as a real one would, and interrupts each
    /// answer with news nobody asked for.
    fn server(desk: Arc<Mutex<Desk>>) -> UnixStream {
        let (ours, theirs) = UnixStream::pair().unwrap();
        std::thread::spawn(move || {
            let mut stream = BufReader::new(theirs);
            let mut version = MAX_VERSION;
            while let Ok((seq, command)) = protocol::read_command_message(&mut stream, version) {
                let w = stream.get_mut();
                let news = Command::SubscribeEvent(SubscriptionEvent {
                    event_facility: SubscriptionEventFacility::Sink,
                    event_type: SubscriptionEventType::Changed,
                    index: Some(0),
                });
                protocol::write_command_message(w, u32::MAX, &news, version).unwrap();
                let mut desk = desk.lock().unwrap();
                let named = |name: &Option<CString>| name.as_deref() == Some(DEFAULT_SINK);
                let done = match command {
                    Command::Auth(auth) => {
                        version = version.min(auth.version);
                        let reply = AuthReply {
                            version: MAX_VERSION,
                            use_memfd: false,
                            use_shm: false,
                        };
                        protocol::write_reply_message(w, seq, &reply, version)
                    }
                    Command::SetClientName(_) => {
                        protocol::write_reply_message(w, seq, &SetClientNameReply { client_id: 7 }, version)
                    }
                    Command::GetSinkInfo(ask) if desk.sink && named(&ask.name) => {
                        let mut info = SinkInfo::new_dummy(0);
                        info.cvolume = desk.volume;
                        info.muted = desk.muted;
                        protocol::write_reply_message(w, seq, &info, version)
                    }
                    Command::SetSinkVolume(set) if desk.sink && named(&set.device_name) => {
                        desk.volume = set.volume;
                        desk.writes += 1;
                        protocol::write_ack_message(w, seq)
                    }
                    Command::SetSinkMute(set) if desk.sink && named(&set.device_name) => {
                        desk.muted = set.mute;
                        protocol::write_ack_message(w, seq)
                    }
                    _ => protocol::write_error(w, seq, &PulseError::NoEntity),
                };
                done.unwrap();
            }
        });
        ours
    }

    fn desk(raw: &[u32]) -> Arc<Mutex<Desk>> {
        Arc::new(Mutex::new(Desk {
            volume: volumes(raw),
            muted: false,
            sink: true,
            writes: 0,
        }))
    }

    const FULL: u32 = 0x10000;

    #[test]
    fn reads_the_default_sink() {
        let desk = desk(&[FULL / 4, FULL / 2]);
        let mut sink = Sink::greet(server(desk.clone()), DEFAULT_SINK).unwrap();
        assert_eq!(
            sink.level(),
            Ok(Level {
                volume: 0.5,
                muted: false,
                can_mute: true
            })
        );
        assert_eq!(sink.id().as_deref(), Some("Dummy Sink"));
        desk.lock().unwrap().muted = true;
        assert!(sink.level().unwrap().muted);
        // Turned up past full somewhere else: the slider is at its end.
        desk.lock().unwrap().volume = volumes(&[FULL * 3 / 2, FULL * 3 / 2]);
        assert_eq!(sink.level().unwrap().volume, 1.0);
    }

    #[test]
    fn sets_the_volume_and_keeps_the_balance() {
        let desk = desk(&[FULL / 4, FULL / 2]);
        let mut sink = Sink::greet(server(desk.clone()), DEFAULT_SINK).unwrap();
        sink.set_volume(1.0).unwrap();
        assert_eq!(desk.lock().unwrap().volume, volumes(&[FULL / 2, FULL]));
        assert_eq!(sink.level().unwrap().volume, 1.0);
        sink.set_volume(0.25).unwrap();
        assert_eq!(desk.lock().unwrap().volume, volumes(&[FULL / 8, FULL / 4]));
        // From silence there is no balance left to keep.
        sink.set_volume(0.0).unwrap();
        sink.set_volume(0.5).unwrap();
        assert_eq!(desk.lock().unwrap().volume, volumes(&[FULL / 2, FULL / 2]));
        assert_eq!(desk.lock().unwrap().writes, 4);
    }

    #[test]
    fn mutes_and_unmutes() {
        let desk = desk(&[FULL, FULL]);
        let mut sink = Sink::greet(server(desk.clone()), DEFAULT_SINK).unwrap();
        sink.set_muted(true).unwrap();
        assert!(desk.lock().unwrap().muted);
        assert!(sink.level().unwrap().muted);
        sink.set_muted(false).unwrap();
        assert!(!sink.level().unwrap().muted);
        // The volume is left where it was.
        assert_eq!(sink.level().unwrap().volume, 1.0);
    }

    #[test]
    fn says_when_there_is_no_sink_or_no_server() {
        let desk = desk(&[FULL, FULL]);
        desk.lock().unwrap().sink = false;
        let mut sink = Sink::greet(server(desk), DEFAULT_SINK).unwrap();
        assert_eq!((sink.level(), sink.id()), (Err(NO_SINK), None));
        assert_eq!(sink.set_volume(0.5), Err(NO_SINK));
        assert_eq!(sink.set_muted(true), Err(NO_SINK));
        // A server that hangs up.
        let (ours, theirs) = UnixStream::pair().unwrap();
        drop(theirs);
        assert!(Sink::greet(ours, DEFAULT_SINK).is_err());
    }

    /// Whatever sound server the machine has (a build machine has none),
    /// asking must answer one way or the other, and an answer must be in
    /// range. Nothing is changed.
    #[test]
    fn asking_this_machine_answers() {
        match Sink::open().and_then(|mut sink| sink.level()) {
            Ok(level) => {
                println!("the default sink here: {level:?}");
                assert!((0.0..=1.0).contains(&level.volume));
            }
            Err(why) => assert!(why == NO_SERVER || why == NO_SINK),
        }
    }

    /// A sink of the sound server here: the default one, or the one named
    /// in `BUTTERCANDY_TEST_SINK`.
    fn real_sink() -> Sink {
        let name = match std::env::var("BUTTERCANDY_TEST_SINK") {
            Ok(name) => CString::new(name).unwrap(),
            Err(_) => DEFAULT_SINK.to_owned(),
        };
        let path = pulseaudio::socket_path_from_env().expect("a sound server");
        Sink::greet(UnixStream::connect(path).unwrap(), &name).unwrap()
    }

    /// The real server takes a volume and a mute from here, as written.
    /// What it is sent is what the sink is set to already, so nothing is
    /// heard to change. By hand: `cargo test real_sink -- --ignored`.
    #[test]
    #[ignore = "writes to the sound server of the machine it runs on"]
    fn a_real_sink_takes_back_what_it_has() {
        let mut sink = real_sink();
        let before = sink.info().unwrap();
        sink.set_channels(before.cvolume).unwrap();
        sink.mute(before.muted).unwrap();
        let after = sink.info().unwrap();
        println!("{:?}: {:?}, muted {}", after.name, after.cvolume, after.muted);
        assert_eq!((after.cvolume, after.muted), (before.cvolume, before.muted));
    }

    /// The real server does as it is told: a sink is turned a little up or
    /// down and muted the other way, read back, and put back as it was. It
    /// is heard on a sink that is playing, so name one that is not. By hand:
    /// `BUTTERCANDY_TEST_SINK=<name> cargo test real_sink -- --ignored`.
    #[test]
    #[ignore = "changes a sink of the sound server it runs on, for a moment"]
    fn a_real_sink_moves_and_goes_back() {
        if std::env::var("BUTTERCANDY_TEST_SINK").is_err() {
            println!("no sink named in BUTTERCANDY_TEST_SINK: nothing done");
            return;
        }
        let mut sink = real_sink();
        let before = sink.info().unwrap();
        let was = sink.level().unwrap();
        let to = if was.volume > 0.5 {
            was.volume - 0.05
        } else {
            was.volume + 0.05
        };
        let moved = sink.set_volume(to).and_then(|()| sink.level());
        let muted = sink.set_muted(!was.muted).and_then(|()| sink.level());
        // Back as it was, whatever came of that.
        sink.set_channels(before.cvolume).unwrap();
        sink.mute(before.muted).unwrap();
        let after = sink.info().unwrap();
        println!("{:?}: was {was:?}, to {to}: {moved:?}, then {muted:?}", after.name);
        assert_eq!((after.cvolume, after.muted), (before.cvolume, before.muted));
        assert!((moved.unwrap().volume - to).abs() < 0.02);
        assert_eq!(muted.unwrap().muted, !was.muted);
    }

    #[test]
    fn scaling_rounds_to_the_nearest_step() {
        assert_eq!(scaled(&volumes(&[3, 2]), 2), volumes(&[2, 1]));
        assert_eq!(scaled(&volumes(&[0, 0]), 40_000), volumes(&[40_000, 40_000]));
        assert_eq!(loudest(&volumes(&[5, 9, 7])), 9);
    }
}
