//! The seven daily footer scenes. Art is drawn by the shell; this is the data.

pub struct Scene {
    pub name: &'static str,
    pub bg: ([u8; 3], [u8; 3]),
    pub ink: [u8; 3],
    pub accent: [u8; 3],
    pub mark: &'static str,
    pub lines: [&'static str; 2],
}

pub const ALL_DONE_LINES: [&str; 2] = ["All done!", "You bloomed today."];

pub const SCENES: [Scene; 7] = [
    Scene { name: "sprout", bg: ([0xFA, 0xF6, 0xEE], [0xF4, 0xEE, 0xE2]), ink: [0x7C, 0x75, 0x66], accent: [0xD4, 0x57, 0x7A], mark: "mark-heart-outline", lines: ["Small steps,", "big progress."] },
    Scene { name: "sunny",  bg: ([0xEE, 0xF5, 0xFC], [0xF3, 0xF0, 0xFA]), ink: [0x5B, 0x6B, 0x82], accent: [0xE9, 0xA9, 0x3A], mark: "mark-star",  lines: ["Slow progress", "is still progress."] },
    Scene { name: "coffee", bg: ([0xFB, 0xF4, 0xEA], [0xF5, 0xEA, 0xDB]), ink: [0x7A, 0x5F, 0x48], accent: [0xB9, 0x81, 0x58], mark: "mark-cup",     lines: ["One task", "at a time."] },
    Scene { name: "night",  bg: ([0xF2, 0xEF, 0xFB], [0xE9, 0xE5, 0xF7]), ink: [0x6B, 0x5E, 0x91], accent: [0x9C, 0x86, 0xD6], mark: "mark-moon",  lines: ["Rest is part", "of the work."] },
    Scene { name: "cactus", bg: ([0xEE, 0xF7, 0xF0], [0xE5, 0xF2, 0xE9]), ink: [0x4F, 0x7A, 0x5B], accent: [0xE5, 0x8F, 0xA8], mark: "mark-flower",   lines: ["Stay sharp,", "stay kind."] },
    Scene { name: "peaks",  bg: ([0xFD, 0xF2, 0xEA], [0xFA, 0xE7, 0xDB]), ink: [0x9A, 0x66, 0x50], accent: [0xE5, 0x8F, 0x6B], mark: "mark-triangle",    lines: ["Little by little,", "a lot gets done."] },
    Scene { name: "tulip",  bg: ([0xFD, 0xF0, 0xF4], [0xFA, 0xE5, 0xEC]), ink: [0xA0, 0x55, 0x71], accent: [0xE0, 0x7A, 0x9B], mark: "mark-heart", lines: ["Bloom at", "your own pace."] },
];
