//! The built-in visualizer presets. Each is a WGSL fragment defining
//! `fn scene(uv: vec2f) -> vec3f`; see `shaders/preset_header.wgsl` for what
//! it can call.

/// A family of presets. The interface shows one genre at a time.
pub struct Genre {
    pub name: &'static str,
}

/// In the order the interface lists them, and the G key steps through
/// them. A fresh install starts in the first.
pub const GENRES: &[Genre] = &[
    Genre { name: "Liquidic" },
    Genre { name: "Fractals" },
    Genre { name: "Diagrams" },
    Genre { name: "Automata" },
    Genre { name: "Classics" },
];

pub const LIQUIDIC: usize = 0;
pub const FRACTALS: usize = 1;
pub const DIAGRAMS: usize = 2;
pub const AUTOMATA: usize = 3;
pub const CLASSICS: usize = 4;

pub struct Preset {
    pub id: &'static str,
    pub name: &'static str,
    /// Which of `GENRES` it belongs to. A genre's presets sit together in
    /// `PRESETS`.
    pub genre: usize,
    pub source: &'static str,
    /// How many pixel rows along the top and the bottom edge of its frame
    /// the preset keeps as memory rather than picture. Memory means nothing
    /// at another resolution: when the render scale changes the picture is
    /// carried over and these rows start empty, as they do when the preset
    /// is first shown.
    pub memory: (u32, u32),
    /// A palette that shows it off, for `--sheet presets`.
    pub showcase: &'static str,
    /// It keeps hidden state: instead of `scene` it defines `state`, four
    /// numbers a pixel that are kept from frame to frame and never shown,
    /// and `show`, which makes the picture from them in a second pass.
    pub stateful: bool,
    /// For a preset that keeps state: how many rows of it to keep, whatever
    /// the size of the picture (its width follows the picture's shape), so
    /// that a simulation runs the same at every resolution. 0 keeps one for
    /// each pixel of the picture.
    pub state_rows: u32,
    /// For a preset that keeps state: how many sets of four numbers a pixel
    /// it keeps, 1 to `MAX_LAYERS`. With more than one, `state` returns them
    /// together as a `Layers` and reads the frame before's from `tPrev`,
    /// `tPrev1` and on; see `shaders/preset_header.wgsl`.
    pub state_layers: u32,
    /// For a preset that keeps state: how many times `state` runs in a
    /// sixtieth of a second. A stiff simulation stays stable in more,
    /// shorter steps. A shorter frame runs its share of them, at least one;
    /// a longer one runs them all and no more, so on a GPU that cannot keep
    /// up the state falls behind the clock, rather than each frame taking
    /// more steps and so longer still. With 1, `state` runs once a frame.
    pub state_steps: u32,
}

/// The most sets of four numbers a pixel a preset can keep.
pub const MAX_LAYERS: u32 = 4;

macro_rules! preset {
    ($genre:expr, $id:literal, $name:literal, $showcase:literal) => {
        preset!($genre, $id, $name, $showcase, (0, 0))
    };
    ($genre:expr, $id:literal, $name:literal, $showcase:literal, $memory:expr) => {
        Preset {
            id: $id,
            name: $name,
            genre: $genre,
            source: include_str!(concat!("shaders/presets/", $id, ".wgsl")),
            memory: $memory,
            showcase: $showcase,
            stateful: false,
            state_rows: 0,
            state_layers: 1,
            state_steps: 1,
        }
    };
}

pub const PRESETS: &[Preset] = &[
    preset!(LIQUIDIC, "suminagashi", "Suminagashi", "buttercandy", (1, 0)),
    Preset {
        stateful: true,
        state_rows: 540,
        ..preset!(LIQUIDIC, "light-show", "Light Show", "jellybean")
    },
    preset!(LIQUIDIC, "ink-drop", "Ink Drop", "aurora", (1, 0)),
    Preset {
        stateful: true,
        state_rows: 1080,
        state_layers: 2,
        state_steps: 6,
        ..preset!(LIQUIDIC, "watercolor", "Watercolor", "inferno", (1, 0))
    },
    Preset {
        stateful: true,
        ..preset!(FRACTALS, "jawbreaker", "Jawbreaker", "jellybean")
    },
    preset!(FRACTALS, "gumball", "Gumball", "jellybean"),
    preset!(FRACTALS, "gingerbread", "Gingerbread", "caramel"),
    preset!(FRACTALS, "lollipop", "Lollipop", "bubblegum"),
    preset!(FRACTALS, "humbug", "Humbug", "citrus"),
    preset!(FRACTALS, "rock-candy", "Rock Candy", "frost"),
    preset!(FRACTALS, "pearl", "Pearl", "moonlight"),
    preset!(DIAGRAMS, "groove", "Groove", "noir"),
    preset!(DIAGRAMS, "tonnetz", "Tonnetz", "aurora"),
    preset!(DIAGRAMS, "loom", "Loom", "lagoon"),
    preset!(DIAGRAMS, "soundstage", "Soundstage", "synthwave"),
    preset!(DIAGRAMS, "refrain", "Refrain", "jellybean"),
    Preset {
        stateful: true,
        state_layers: 2,
        ..preset!(AUTOMATA, "orchestrion", "Orchestrion", "buttercandy")
    },
    preset!(CLASSICS, "skyline", "Skyline", "ember"),
    preset!(CLASSICS, "corona", "Corona", "aurora"),
    preset!(CLASSICS, "wormhole", "Wormhole", "lagoon"),
    preset!(CLASSICS, "synthgrid", "Synthgrid", "synthwave"),
    preset!(CLASSICS, "ribbon", "Ribbon", "toxic", (4, 5)),
    preset!(CLASSICS, "kaleido", "Kaleido", "synthwave"),
    preset!(CLASSICS, "sprinkles", "Sprinkles", "sherbet"),
    preset!(CLASSICS, "gumdrop", "Gumdrop", "buttercandy"),
    preset!(CLASSICS, "sugarplum", "Sugarplum", "jellybean"),
];

pub const FULLSCREEN: &str = include_str!("shaders/fullscreen.wgsl");
const HEADER: &str = include_str!("shaders/preset_header.wgsl");
const FRACTAL: &str = include_str!("shaders/fractal.wgsl");
const DIAGRAM: &str = include_str!("shaders/diagram.wgsl");
const MACHINE: &str = include_str!("shaders/automata.wgsl");
const FOOTER: &str = include_str!("shaders/preset_footer.wgsl");
const MAIN: &str = include_str!("shaders/preset_main.wgsl");
const STATE: &str = include_str!("shaders/preset_state.wgsl");
const SHOW: &str = include_str!("shaders/preset_show.wgsl");

/// The complete shader module source for a preset's body. The body goes
/// first (WGSL does not mind the order of declarations) so that the line
/// numbers in a compile error are the line numbers of the preset's own file.
/// The fractals, the diagrams and the automata also get what their genre
/// shares, and a preset that keeps state gets the two passes that go with it.
pub fn assemble(body: &str, preset: &Preset) -> String {
    let shared = match preset.genre {
        FRACTALS => FRACTAL,
        DIAGRAMS => DIAGRAM,
        AUTOMATA => MACHINE,
        _ => "",
    };
    let passes = match (preset.stateful, preset.state_layers) {
        (false, _) => MAIN.to_string(),
        (true, 0 | 1) => format!("{STATE}\n{SHOW}"),
        (true, n) => format!("{}\n{SHOW}", layered(n)),
    };
    format!("{body}\n{FULLSCREEN}\n{HEADER}\n{shared}\n{FOOTER}\n{passes}")
}

/// The state pass of a preset that keeps `n` sets of four numbers a pixel:
/// the textures the frame before's sets are read from, with a `kept` for
/// each, the `Layers` that `state` returns, and the pass that writes them
/// all at once.
fn layered(n: u32) -> String {
    let n = n.clamp(2, MAX_LAYERS) as usize;
    let list = |f: &dyn Fn(usize) -> String| (0..n).map(f).collect::<Vec<_>>().join(", ");
    let mut s = String::from("\n// The state pass of a preset that keeps more than four numbers a pixel.\n");
    for i in 1..n {
        s += &format!("@group(1) @binding({}) var tPrev{i}: texture_2d<f32>;\n", i + 1);
        s += &format!(
            "fn kept{i}(uv: vec2f) -> vec4f {{\n  return textureSampleLevel(tPrev{i}, sClamp, uv, 0.0);\n}}\n"
        );
    }
    s += &format!("struct Layers {{ {} }}\n", list(&|i| format!("l{i}: vec4f")));
    s += &format!(
        "struct LayersOut {{ {} }}\n",
        list(&|i| format!("@location({i}) l{i}: vec4f"))
    );
    s += "fn keepable(s: vec4f) -> vec4f {\n  return clamp(select(s, vec4f(0.0), s != s), vec4f(-60000.0), vec4f(60000.0));\n}\n";
    s += &format!(
        "@fragment\nfn fs_main(in: VsOut) -> LayersOut {{\n  loadGlobals();\n  let s = state(in.uv);\n  return LayersOut({});\n}}\n",
        list(&|i| format!("keepable(s.l{i})"))
    );
    s
}

/// Ids that presets shipped under before they were renamed, so that a
/// setting saved by an older version, or a `--preset` written for one, still
/// finds its preset.
const RENAMED: &[(&str, &str)] = &[("taffy", "suminagashi")];

/// Where preset `id` is in `PRESETS`; an id it does not know gets the first
/// preset, the one a fresh install starts on.
pub fn index_of(id: &str) -> usize {
    let id = RENAMED.iter().find(|(old, _)| *old == id).map_or(id, |&(_, new)| new);
    PRESETS.iter().position(|p| p.id == id).unwrap_or(0)
}

/// The presets of a genre, as indices into `PRESETS`, in order.
pub fn in_genre(genre: usize) -> impl Iterator<Item = usize> + Clone {
    (0..PRESETS.len()).filter(move |&i| PRESETS[i].genre == genre)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Parse and validate a complete WGSL module, without a GPU.
    fn validate(name: &str, source: &str) {
        let module =
            naga::front::wgsl::parse_str(source).unwrap_or_else(|e| panic!("{name}:\n{}", e.emit_to_string(source)));
        let mut validator =
            naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::empty());
        if let Err(e) = validator.validate(&module) {
            panic!("{name}:\n{}", e.emit_to_string(source));
        }
    }

    #[test]
    fn every_preset_is_valid_wgsl() {
        for p in PRESETS {
            validate(p.id, &assemble(p.source, p));
        }
    }

    #[test]
    fn layered_state_passes_are_valid_wgsl() {
        // Every number of sets of state a preset can keep, each read and
        // kept again.
        for n in 2..=MAX_LAYERS {
            let preset = Preset {
                state_layers: n,
                ..PRESETS[index_of("watercolor")]
            };
            let sets: Vec<String> = (0..n)
                .map(|i| {
                    if i == 0 {
                        "kept(uv)".into()
                    } else {
                        format!("kept{i}(uv)")
                    }
                })
                .collect();
            let body = format!(
                "fn state(uv: vec2f) -> Layers {{ return Layers({}); }}\nfn show(uv: vec2f) -> vec3f {{ return kept(uv).rgb; }}\n",
                sets.join(", ")
            );
            validate(&format!("{n} layers"), &assemble(&body, &preset));
        }
    }

    #[test]
    fn pipeline_shaders_are_valid_wgsl() {
        validate("post", &format!("{FULLSCREEN}\n{}", include_str!("shaders/post.wgsl")));
        validate("blur", &format!("{FULLSCREEN}\n{}", include_str!("shaders/blur.wgsl")));
        validate("ui", include_str!("shaders/ui.wgsl"));
    }

    /// The memory rows declared in the table are the ones the shaders keep.
    #[test]
    fn memory_rows_match_the_shaders() {
        let source = |id| PRESETS[index_of(id)].source;
        for p in PRESETS {
            let (top, bottom) = match p.id {
                // Pixels in the top row: one for Suminagashi, 49 for Ink Drop
                // and 24 for Watercolor.
                "suminagashi" | "ink-drop" | "watercolor" => (1, 0),
                "ribbon" => (4, 5),
                _ => (0, 0),
            };
            assert_eq!(p.memory, (top, bottom), "{}", p.id);
        }
        assert!(source("suminagashi").contains("textureLoad(tPrev, vec2i(0, 0), 0)"));
        assert!(source("ink-drop").contains("textureLoad(tPrev, vec2i(x, 0), 0)"));
        assert!(source("watercolor").contains("textureLoad(tPrev, vec2i(i, 0), 0)"));
        assert!(source("watercolor").contains("pix.y == 0 && pix.x < M_COUNT"));
        assert!(source("ribbon").contains("const TOP_ROWS: i32 = 4;"));
        assert!(source("ribbon").contains("const BOTTOM_ROWS: i32 = 5;"));
        // Nothing else reads its previous frame texel by texel, but for the
        // presets whose whole frame is state.
        for p in PRESETS.iter().filter(|p| p.memory == (0, 0) && !p.stateful) {
            assert!(!p.source.contains("textureLoad(tPrev"), "{} keeps memory", p.id);
        }
    }

    /// Every genre has presets, and they sit together, so that stepping
    /// through `PRESETS` never leaves a genre and comes back to it.
    #[test]
    fn genres_are_contiguous() {
        for (g, genre) in GENRES.iter().enumerate() {
            let members: Vec<usize> = in_genre(g).collect();
            assert!(!members.is_empty(), "genre {} is empty", genre.name);
            assert_eq!(
                members.last().unwrap() - members[0] + 1,
                members.len(),
                "{}",
                genre.name
            );
        }
        assert!(PRESETS.iter().all(|p| p.genre < GENRES.len()));
    }

    /// A fresh install starts on the first preset of the first genre listed,
    /// and so does a preset id that is not known.
    #[test]
    fn the_default_preset_comes_first() {
        let default = index_of(&crate::settings::Settings::default().preset);
        assert_eq!(default, 0, "{} is not the first preset", PRESETS[default].id);
        assert_eq!(PRESETS[default].genre, 0);
        assert_eq!(index_of("no-such-preset"), default);
    }

    #[test]
    fn showcase_palettes_exist() {
        for p in PRESETS {
            assert!(
                crate::palette::PALETTES.iter().any(|pal| pal.id == p.showcase),
                "{} names palette {}",
                p.id,
                p.showcase
            );
        }
    }

    #[test]
    fn preset_ids_are_unique() {
        for (i, p) in PRESETS.iter().enumerate() {
            assert_eq!(index_of(p.id), i, "duplicate preset id {}", p.id);
        }
    }

    #[test]
    fn renamed_presets_answer_to_their_old_ids() {
        for &(old, new) in RENAMED {
            assert!(PRESETS.iter().all(|p| p.id != old), "{old} is a preset's id again");
            assert_eq!(PRESETS[index_of(old)].id, new, "{old} should find {new}");
        }
    }
}
