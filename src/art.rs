//! Vector art: the footer scenes (split into layers so each can be drawn on its own), the header
//! sprout and the pin glyph. All of it is SVG, rendered with resvg; nothing depends on emoji fonts.

pub struct Layer {
    pub svg: &'static str,
}

pub const SCENE_ART: [&[Layer]; 7] = [
    // sprout
    &[
        Layer { svg: r##"<ellipse cx="30" cy="54" rx="14" ry="3" fill="#E9E4D8"/>"## },
        Layer {
            svg: r##"<path d="M30 54V30" stroke="#6FAE7E" stroke-width="3" stroke-linecap="round"/>
<path d="M30 36c-2-9-9-13-18-12 1 9 8 13 18 12Z" fill="#8CC79A"/><path d="M30 31c1-9 8-14 17-14 0 9-7 14-17 14Z" fill="#6FAE7E"/>"##,
        },
    ],
    // sunny
    &[
        Layer {
            svg: r##"<g fill="#F6C86B">
<rect x="23" y="7" width="2.4" height="6" rx="1.2" transform="rotate(0 24 24)"/><rect x="23" y="7" width="2.4" height="6" rx="1.2" transform="rotate(45 24 24)"/>
<rect x="23" y="7" width="2.4" height="6" rx="1.2" transform="rotate(90 24 24)"/><rect x="23" y="7" width="2.4" height="6" rx="1.2" transform="rotate(135 24 24)"/>
<rect x="23" y="7" width="2.4" height="6" rx="1.2" transform="rotate(180 24 24)"/><rect x="23" y="7" width="2.4" height="6" rx="1.2" transform="rotate(225 24 24)"/>
<rect x="23" y="7" width="2.4" height="6" rx="1.2" transform="rotate(270 24 24)"/><rect x="23" y="7" width="2.4" height="6" rx="1.2" transform="rotate(315 24 24)"/></g>"##,
        },
        Layer { svg: r##"<circle cx="24" cy="24" r="9" fill="#F6C86B"/>"## },
        Layer {
            svg: r##"<path d="M20 46a8 8 0 0 1 3-15.5A10 10 0 0 1 42 30a7.5 7.5 0 0 1 2 16Z" fill="#fff"/><path d="M20 46a8 8 0 0 1 3-15.5A10 10 0 0 1 42 30a7.5 7.5 0 0 1 2 16Z" fill="none" stroke="#DCE6F2" stroke-width="1.5"/>"##,
        },
    ],
    // coffee
    &[
        Layer { svg: r##"<path d="M22 22c-3-4 3-6 0-10" fill="none" stroke="#CDB59C" stroke-width="2.2" stroke-linecap="round"/>"## },
        Layer { svg: r##"<path d="M30 22c-3-4 3-6 0-10" fill="none" stroke="#CDB59C" stroke-width="2.2" stroke-linecap="round"/>"## },
        Layer { svg: r##"<path d="M38 22c-3-4 3-6 0-10" fill="none" stroke="#CDB59C" stroke-width="2.2" stroke-linecap="round"/>"## },
        Layer {
            svg: r##"<path d="M14 27h32v12a10 10 0 0 1-10 10H24a10 10 0 0 1-10-10Z" fill="#E7C7A6"/><path d="M46 31h3a5 5 0 0 1 0 10h-3" fill="none" stroke="#E7C7A6" stroke-width="3.5"/>
<ellipse cx="30" cy="27" rx="16" ry="3" fill="#A87B55"/><ellipse cx="30" cy="54" rx="16" ry="2.5" fill="#EADBC8"/>"##,
        },
    ],
    // night
    &[
        Layer {
            svg: r##"<path d="M36 12a18 18 0 1 0 12 30A15 15 0 0 1 36 12Z" fill="#F3D98B"/><circle cx="30" cy="34" r="2" fill="#E7C66E"/><circle cx="37" cy="41" r="1.4" fill="#E7C66E"/>"##,
        },
        Layer { svg: r##"<path d="M14 14l1.5 3.5L19 19l-3.5 1.5L14 24l-1.5-3.5L9 19l3.5-1.5Z" fill="#B9A8EA"/>"## },
        Layer { svg: r##"<path d="M50 10l1 2.2 2.2.8-2.2.8-1 2.2-1-2.2-2.2-.8 2.2-.8Z" fill="#B9A8EA"/>"## },
        Layer { svg: r##"<circle cx="48" cy="50" r="1.6" fill="#B9A8EA"/>"## },
    ],
    // cactus
    &[
        Layer {
            svg: r##"<rect x="24" y="14" width="12" height="30" rx="6" fill="#7DB88A"/>
<path d="M24 30h-4a4 4 0 0 1-4-4v-5a3 3 0 0 1 6 0v3h2" fill="#7DB88A"/><path d="M36 26h3v-4a3 3 0 0 1 6 0v6a4 4 0 0 1-4 4h-5" fill="#7DB88A"/>
<circle cx="30" cy="13" r="3.4" fill="#F2A7BB"/><circle cx="30" cy="13" r="1.3" fill="#F6C86B"/>"##,
        },
        Layer { svg: r##"<path d="M18 42h24l-3 13H21Z" fill="#E7A98A"/><rect x="16" y="40" width="28" height="5" rx="2" fill="#DB957A"/>"## },
    ],
    // peaks
    &[
        Layer { svg: r##"<circle cx="40" cy="22" r="7" fill="#F6B98E"/>"## },
        Layer {
            svg: r##"<path d="M4 52l18-26 10 13 6-7 18 20Z" fill="#D9A08A"/><path d="M22 26l5 7-5-2-4 3Z" fill="#fff" opacity=".8"/><path d="M22 52l14-16 20 16Z" fill="#C48370"/>"##,
        },
        Layer { svg: r##"<path d="M8 18h10M12 14h8" stroke="#fff" stroke-width="2.4" stroke-linecap="round"/>"## },
    ],
    // tulip
    &[
        Layer { svg: r##"<ellipse cx="30" cy="55" rx="13" ry="2.6" fill="#F3D5DF"/>"## },
        Layer {
            svg: r##"<path d="M30 55V28" stroke="#7DB88A" stroke-width="3" stroke-linecap="round"/>
<path d="M30 46c-8-1-12-7-12-12 7 0 11 5 12 12Z" fill="#8CC79A"/>
<path d="M20 16c0 10 4 15 10 15s10-5 10-15l-5 4-5-7-5 7Z" fill="#F29BB5"/><path d="M30 13l-5 7 5 11 5-11Z" fill="#E77F9F"/>"##,
        },
    ],
];

pub fn scene_layer_svg(inner: &str) -> String {
    format!(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 60 60" width="60" height="60">{inner}</svg>"#)
}

/// Header sprout (22 px, `currentColor` = green).
pub const LOGO_SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24">
<path d="M12 21V11" stroke="#5DA271" stroke-width="2" stroke-linecap="round" fill="none"/>
<path d="M12 12C12 7.5 8.5 5 4 5c0 4.5 3 7 8 7Z" fill="#5DA271"/>
<path d="M12 10c0-3.8 3-6 7-6 0 3.8-2.6 6-7 6Z" fill="#5DA271" opacity=".75"/></svg>"##;

/// White so it can be tinted to any colour at paint time.
pub const PIN_SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="M15 3l6 6-3 1-4 4 .5 4.5L13 20l-4-4-5 5-1-1 5-5-4-4 1.5-1.5L10 10l4-4 1-3Z" fill="#fff"/></svg>"##;
