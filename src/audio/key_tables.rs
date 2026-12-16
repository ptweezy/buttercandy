//! What the key is followed by (key.rs): counted by teach/key_tables.py, which
//! says how. Do not change by hand.
//!
//! From the chords BTC heard in 5818 songs of the Free Music Archive and of a
//! private collection (as pull_tables.rs), 19425 minutes, and from the marks
//! of 2700 songs of the Artificial Audio Multitracks dataset (AAM, CC BY 4.0:
//! THIRD-PARTY.md), 6758 minutes.

/// How much of the time each chord sounds, in a major key and in a minor one,
/// by its root above the tonic, the major chords first and then the minor: in
/// songs as they are, which now and then take a chord from outside their key.
#[rustfmt::skip]
pub const BORROWS: [[f32; 24]; 2] = [
    [0.47251, 0.00553406, 0.0138407, 0.0128835, 0.00504288, 0.173081, 0.00366948, 0.0865931, 0.0103694, 0.00663995, 0.0286291, 0.00277144, 0.02845, 0.000998387, 0.0309613, 0.000998387, 0.0140784, 0.0184969, 0.000998387, 0.0137957, 0.000998387, 0.0640259, 0.0030234, 0.00160967],
    [0.0527581, 0.0127261, 0.00526187, 0.0734118, 0.00245602, 0.0501599, 0.00339179, 0.0371285, 0.173581, 0.00251939, 0.0599521, 0.00621962, 0.378884, 0.00165157, 0.00511058, 0.00233147, 0.00155394, 0.0847055, 0.000999884, 0.0311478, 0.00352696, 0.00299433, 0.00597474, 0.00155248],
];

/// The same in songs that keep to the scale: any other chord next to never.
#[rustfmt::skip]
pub const KEEPS: [[f32; 24]; 2] = [
    [0.425543, 0.0005, 0.0005, 0.0005, 0.0005, 0.19843, 0.0005, 0.140246, 0.0005, 0.0005, 0.0005, 0.0005, 0.0005, 0.0005, 0.0733364, 0.0005, 0.0493667, 0.0005, 0.0005, 0.0005, 0.0005, 0.104078, 0.0005, 0.0005],
    [0.0005, 0.0005, 0.0005, 0.112171, 0.0005, 0.0005, 0.0005, 0.0005, 0.19521, 0.0005, 0.115044, 0.0005, 0.375619, 0.0005, 0.0005, 0.0005, 0.0005, 0.119486, 0.0005, 0.0734708, 0.0005, 0.0005, 0.0005, 0.0005],
];
