//! Color palettes. Each is a cyclic gradient the shaders sample with `pal(t)`,
//! plus a pair of accents that re-skin the interface to match. Any number of
//! other colors that go with them are made from these (family.rs).

pub struct Palette {
    pub id: &'static str,
    pub name: &'static str,
    /// sRGB stops, evenly spaced, wrapping from the last back to the first.
    pub stops: &'static [u32],
    /// The color each voice of the music owns, in every preset: kick,
    /// snare, hats, bass line, melody. Chosen to be as far apart as the
    /// palette allows, so that what a thing is reacting to can be told by
    /// its color.
    pub voices: [u32; 5],
    /// Interface accent gradient.
    pub accent: [u32; 2],
}

pub const PALETTES: &[Palette] = &[
    Palette {
        id: "buttercandy",
        name: "Buttercandy",
        stops: &[0xff4f9a, 0xff8c61, 0xffd166, 0xfff3b0, 0xffa8d8, 0xc77dff],
        voices: [0xff4f9a, 0xffd166, 0xfff3b0, 0xc77dff, 0xff8c61],
        accent: [0xffd166, 0xff4f9a],
    },
    Palette {
        id: "aurora",
        name: "Aurora",
        stops: &[0x00f5a0, 0x00d9f5, 0x4d7cff, 0xa855f7, 0x2ef0d0],
        voices: [0xa855f7, 0x00f5a0, 0xc8fff2, 0x4d7cff, 0x00d9f5],
        accent: [0x00f5a0, 0x4d7cff],
    },
    Palette {
        id: "synthwave",
        name: "Synthwave",
        stops: &[0xff2a6d, 0xff6ac1, 0xb967ff, 0x3d5afe, 0x05d9e8, 0x7a04eb],
        voices: [0xff2a6d, 0x05d9e8, 0xffc2ea, 0x3d5afe, 0xb967ff],
        accent: [0x05d9e8, 0xff2a6d],
    },
    Palette {
        id: "ember",
        name: "Ember",
        stops: &[0xff3c00, 0xff7b00, 0xffb300, 0xffe08a, 0xff5e3a, 0xc1121f],
        voices: [0xff3c00, 0xffb300, 0xffe08a, 0xc1121f, 0xff7b00],
        accent: [0xffb300, 0xff3c00],
    },
    Palette {
        id: "lagoon",
        name: "Lagoon",
        stops: &[0x0077ff, 0x00b4d8, 0x48f0c8, 0xcaf0f8, 0x5390ff, 0x3a0ca3],
        voices: [0x0077ff, 0x48f0c8, 0xcaf0f8, 0x7b4dff, 0x00b4d8],
        accent: [0x48f0c8, 0x0077ff],
    },
    Palette {
        id: "sherbet",
        name: "Sherbet",
        stops: &[0xff9aa2, 0xffb7b2, 0xffdac1, 0xe2f0cb, 0xb5ead7, 0xc7ceea],
        voices: [0xff9aa2, 0xb5ead7, 0xfff4e6, 0xc7ceea, 0xffdac1],
        accent: [0xffdac1, 0xc7ceea],
    },
    Palette {
        id: "toxic",
        name: "Toxic",
        stops: &[0xaaff00, 0x39ff14, 0x00ff87, 0xd4ff3a, 0x00c2a8],
        voices: [0x39ff14, 0xd4ff3a, 0xeaffb0, 0x00c2a8, 0x00ff87],
        accent: [0xaaff00, 0x00ff87],
    },
    Palette {
        id: "noir",
        name: "Noir",
        stops: &[0xffffff, 0xb8c0cc, 0xf5f7fa, 0x8d99ae, 0xe9ecef],
        voices: [0xffffff, 0x8d99ae, 0xe9ecef, 0x5c677d, 0xb8c0cc],
        accent: [0xffffff, 0x8d99ae],
    },
    // Pink and baby blue.
    Palette {
        id: "bubblegum",
        name: "Bubblegum",
        stops: &[0xff5fa2, 0xff9ecf, 0xffd6ec, 0x9ad8ff, 0x5aa9ff, 0xb48cff],
        voices: [0xff5fa2, 0x7fe0ff, 0xfff0f8, 0x4f7dff, 0xc79bff],
        accent: [0xff9ecf, 0x5aa9ff],
    },
    // Lemon, lime, orange and pink grapefruit.
    Palette {
        id: "citrus",
        name: "Citrus",
        stops: &[0xffe14d, 0xc6f23c, 0x4be07a, 0xffa62b, 0xff6b4a, 0xff4d8d],
        voices: [0xff9a1f, 0xffe14d, 0xfffbd1, 0x3ddc84, 0xff4d8d],
        accent: [0xffe14d, 0xff6b4a],
    },
    // Candy-cane red and white, with mint.
    Palette {
        id: "peppermint",
        name: "Peppermint",
        stops: &[0xff3b4e, 0xffd0d6, 0xffffff, 0x9af5d6, 0x20c997, 0xff7a88],
        voices: [0xff3b4e, 0xffffff, 0xd6fff2, 0x14a37f, 0xff8fa0],
        accent: [0xff3b4e, 0x20c997],
    },
    // Cream, butterscotch, toffee: one warm hue from light to dark.
    Palette {
        id: "caramel",
        name: "Caramel",
        stops: &[0xfff0d6, 0xf6c98a, 0xe2a45e, 0xc7772e, 0x9c5a2c, 0xffdcae],
        voices: [0xd9843a, 0xffe2b0, 0xfffaf0, 0x9c5a2c, 0xf6b85a],
        accent: [0xf6c98a, 0xc7772e],
    },
    // The whole rainbow, so the five voices are as far apart as colors get.
    Palette {
        id: "jellybean",
        name: "Jellybean",
        stops: &[0xff3355, 0xff8a1f, 0xffe01f, 0x3fe06a, 0x1fc4ff, 0x6a5cff, 0xe04dff],
        voices: [0xff3355, 0xffe01f, 0xeaffff, 0x5a6bff, 0x3fe06a],
        accent: [0xff8a1f, 0xe04dff],
    },
    // Night blues and silver, with the kick in gold.
    Palette {
        id: "moonlight",
        name: "Moonlight",
        stops: &[0x2f44b8, 0x4f6bff, 0x9fb4ff, 0xe8ecff, 0xffd98a, 0x6a4bd6],
        voices: [0xffc857, 0xf2f5ff, 0xbcd0ff, 0x3350e0, 0x9a7bff],
        accent: [0xffd98a, 0x4f6bff],
    },
    // Ice: white through pale blue to periwinkle.
    Palette {
        id: "frost",
        name: "Frost",
        stops: &[0xeafcff, 0xaee9ff, 0x6ecbff, 0x7f9bff, 0xc9c2ff, 0xffffff],
        voices: [0x4fb6ff, 0xffffff, 0xdff8ff, 0x6f7dff, 0x8ff2e3],
        accent: [0xaee9ff, 0x7f9bff],
    },
    // A thermal camera: purple through magenta and orange to pale yellow.
    Palette {
        id: "inferno",
        name: "Inferno",
        stops: &[0x5a1a9a, 0xa02c8f, 0xe34a6a, 0xff9c5e, 0xffe89a],
        voices: [0xe8436b, 0xffe89a, 0xfffbe6, 0x7a2bc4, 0xff9c5e],
        accent: [0xff9c5e, 0xa02c8f],
    },
    // A lamp's filament: white-hot, gold, then red as it cools, with olive,
    // teal and blue beside them. The snare is the gold and the kick the
    // amber.
    Palette {
        id: "filament",
        name: "Filament",
        stops: &[0xfff2d0, 0xf2c15a, 0xe0862e, 0xd23a22, 0x8a9a35, 0x3fc4b0],
        voices: [0xf2a03c, 0xe3cd80, 0x6f9cf0, 0x8fa832, 0x36d1bd],
        accent: [0xf2c15a, 0xd23a22],
    },
    // A Japanese woodblock print: Prussian blue and vermilion on paper.
    Palette {
        id: "woodblock",
        name: "Woodblock",
        stops: &[0x24509e, 0x5a9bd0, 0xb5dbe0, 0xf6e8c8, 0xf5a676, 0xdd4a35],
        voices: [0xe5503a, 0xf2c566, 0xc2e8ef, 0x2f66cc, 0xf79a72],
        accent: [0xf5a676, 0x3f78d8],
    },
    // A peacock's tail feather: the indigo eye in turquoise, then emerald, bronze
    // and copper.
    Palette {
        id: "peacock",
        name: "Peacock",
        stops: &[0x3330cf, 0x1284ea, 0x12c9c1, 0x1fae68, 0xdba63a, 0xc8673a],
        voices: [0x14cfc3, 0xe8a544, 0xe9f0a4, 0x3d3fe8, 0x3dbb5a],
        accent: [0x12c9c1, 0xdba63a],
    },
    // The pink band over the Earth's own shadow, just after sunset.
    Palette {
        id: "dusk",
        name: "Dusk",
        stops: &[0x5468b8, 0x9580c8, 0xe58fb4, 0xffb498, 0xffe3b0, 0xb4c4ea],
        voices: [0xff7f88, 0xffdd8f, 0xd3ddff, 0x6275d2, 0xc09af0],
        accent: [0xffb498, 0x7d7fd0],
    },
    // A gem that is half amethyst and half citrine.
    Palette {
        id: "ametrine",
        name: "Ametrine",
        stops: &[0x5b2db0, 0x8f58ea, 0xc8a2ff, 0xf4e6ff, 0xffd584, 0xf2a534],
        voices: [0xf59622, 0xffdf82, 0xecdfff, 0x6a35dc, 0xb678ff],
        accent: [0xffd584, 0x8f58ea],
    },
    // Coral, sun and turquoise water over deep blue.
    Palette {
        id: "reef",
        name: "Reef",
        stops: &[0x3a7bff, 0x22aef0, 0x3adcc4, 0xffe07a, 0xff8a5c, 0xf2558c],
        voices: [0xff6b57, 0xffd447, 0xd9fbf2, 0x0fb0c4, 0x4f7dff],
        accent: [0x3fe0c0, 0xff8a5c],
    },
    // Copper, and the blue-green it turns.
    Palette {
        id: "verdigris",
        name: "Verdigris",
        stops: &[0xc4602f, 0xf09a5c, 0xffdcb8, 0x9fe8cf, 0x35c2a4, 0x14808a, 0xe8c9a8],
        voices: [0xe5793f, 0xf2ca62, 0xc8f6e8, 0x1f8d98, 0x52d0ae],
        accent: [0xf09a5c, 0x35c2a4],
    },
    // Stained glass: cobalt, emerald, amber and ruby.
    Palette {
        id: "cathedral",
        name: "Cathedral",
        stops: &[0x1b3fc4, 0x3f7bff, 0x18a27c, 0xf7b52c, 0xf0502c, 0xb3123f],
        voices: [0x2f5bff, 0xffc548, 0xe3ecff, 0xc4183f, 0x22b389],
        accent: [0xffc548, 0x3f6bff],
    },
    // The colors stars are: orange giants, white suns and blue giants.
    Palette {
        id: "starlight",
        name: "Starlight",
        stops: &[0xff8038, 0xffb066, 0xffe9cf, 0xcfdeff, 0x9db9ff, 0x5f82ff],
        voices: [0xff7f38, 0xffd58c, 0xe8efff, 0x4a6cff, 0x96b4ff],
        accent: [0xffbe82, 0x7c9bff],
    },
    // Monet's water lilies: periwinkle, wisteria, rose, butter, willow and pond.
    Palette {
        id: "giverny",
        name: "Giverny",
        stops: &[0x7489ee, 0xb58eec, 0xf196c2, 0xffe59c, 0x92d68c, 0x44b0b2],
        voices: [0xb48af6, 0xffdd70, 0xe2f4ec, 0x2fa3a8, 0xf575a8],
        accent: [0xb58eec, 0x92d68c],
    },
    // Garlands of marigolds, with peacock blue, violet and hot pink.
    Palette {
        id: "marigold",
        name: "Marigold",
        stops: &[0xff8f1a, 0xffcb38, 0x17b3a6, 0x6a2bc2, 0xd31c86, 0xff4f5e],
        voices: [0xff8a1a, 0xffda4a, 0xfff2cc, 0xd91f87, 0x16bdb0],
        accent: [0xffcb38, 0xea1f86],
    },
    // A peony from blush to wine, with the gold of its stamens.
    Palette {
        id: "peony",
        name: "Peony",
        stops: &[0x8f1846, 0xd43a68, 0xff7d98, 0xffc4c8, 0xffe2b8, 0xc45fb0],
        voices: [0xf23d6e, 0xffc78c, 0xffe6ec, 0x96308e, 0xff90b6],
        accent: [0xffc4c8, 0xd43a68],
    },
    // Magenta petals round a chartreuse throat, and green leaves.
    Palette {
        id: "orchid",
        name: "Orchid",
        stops: &[0x7a22a8, 0xc436a4, 0xf476c8, 0xdcea70, 0x8fbc3a, 0xffdcef],
        voices: [0xdb3fae, 0xe6f27a, 0xffe6f5, 0x7dad33, 0x9a5cf0],
        accent: [0xf476c8, 0xdcea70],
    },
    // A black-and-white film, but for the red of the lips.
    Palette {
        id: "rouge",
        name: "Rouge",
        stops: &[0xffffff, 0x9aa5b8, 0xe3e7ef, 0x6c778c, 0xe21a3b, 0x9e1230],
        voices: [0xe81c3a, 0xffffff, 0xd5dbe6, 0x66728a, 0xa3adbf],
        accent: [0xf6f7fa, 0xe81c3a],
    },
];

pub const PALETTE_TEXELS: usize = 256;

/// `0xRRGGBB` to sRGB floats.
pub fn rgb(hex: u32) -> [f32; 3] {
    [
        ((hex >> 16) & 255) as f32 / 255.0,
        ((hex >> 8) & 255) as f32 / 255.0,
        (hex & 255) as f32 / 255.0,
    ]
}

impl Palette {
    /// sRGB color at `t` (cyclic).
    pub fn color(&self, t: f32) -> [f32; 3] {
        let n = self.stops.len();
        let x = t.rem_euclid(1.0) * n as f32;
        let i = (x as usize).min(n - 1);
        let f = x - i as f32;
        // Ease between stops so each color gets a little room to itself.
        let f = f * f * (3.0 - 2.0 * f);
        let (a, b) = (rgb(self.stops[i]), rgb(self.stops[(i + 1) % n]));
        [
            a[0] + (b[0] - a[0]) * f,
            a[1] + (b[1] - a[1]) * f,
            a[2] + (b[2] - a[2]) * f,
        ]
    }

    /// The palette as it was written, as RGBA8 sRGB texels: two rows of
    /// `PALETTE_TEXELS`, the gradient and then the voice colors in five
    /// equal blocks. (The texture the shaders read has more to it: family.rs.)
    pub fn texels(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(PALETTE_TEXELS * 2 * 4);
        let mut put = |c: [f32; 3]| {
            out.extend_from_slice(&[
                (c[0] * 255.0 + 0.5) as u8,
                (c[1] * 255.0 + 0.5) as u8,
                (c[2] * 255.0 + 0.5) as u8,
                255,
            ]);
        };
        for i in 0..PALETTE_TEXELS {
            // Sample at texel centers so the texture wraps seamlessly.
            put(self.color((i as f32 + 0.5) / PALETTE_TEXELS as f32));
        }
        for i in 0..PALETTE_TEXELS {
            put(rgb(self.voices[(i * 5 / PALETTE_TEXELS).min(4)]));
        }
        out
    }
}

pub fn index_of(id: &str) -> usize {
    PALETTES.iter().position(|p| p.id == id).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn palettes_are_well_formed() {
        for (i, p) in PALETTES.iter().enumerate() {
            assert_eq!(index_of(p.id), i, "duplicate palette id {}", p.id);
            assert!(p.stops.len() >= 3, "{} needs a gradient", p.id);
            assert!(p.stops.len() <= crate::family::STOPS, "{} has too many stops", p.id);
            assert_eq!(p.texels().len(), PALETTE_TEXELS * 2 * 4);
        }
    }

    /// How far apart two colors look, roughly: distance in sRGB, weighted
    /// toward green, on a 0..1 scale.
    fn apart(a: u32, b: u32) -> f32 {
        let (a, b) = (rgb(a), rgb(b));
        let d = [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
        (0.3 * d[0] * d[0] + 0.5 * d[1] * d[1] + 0.2 * d[2] * d[2]).sqrt()
    }

    #[test]
    fn each_voice_has_a_color_of_its_own() {
        for p in PALETTES {
            for a in 0..5 {
                for b in a + 1..5 {
                    let d = apart(p.voices[a], p.voices[b]);
                    assert!(d > 0.045, "{}: voices {a} and {b} are {d:.3} apart", p.id);
                }
            }
        }
    }
}
