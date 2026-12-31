//! Which characters an icon may not show: an emoji is drawn in its own
//! colors, a blot on the icon's tint, and on some screens a symbol is
//! drawn as one.
//!
//! A character whose default presentation is emoji (Unicode's
//! `Emoji_Presentation`) is drawn in color everywhere. Others with the
//! property `Emoji`, such as ☀, ☁, ✔, and ⏱, are text by default, and
//! headless Chromium and WebKit on Linux draw them so, in one color
//! (`docs/experiments/round-cap.md`); but iOS draws many of them as
//! emoji unless U+FE0E follows, which is why web pages add it to ↩ and
//! ✔. The owner's iPad is such a screen, so every character with the
//! property `Emoji` or `Emoji_Component` is refused, ASCII aside, and
//! the rest of the symbols, ✓, ★, ☾, and ✗ among them, are not.

/// The ranges, inclusive and sorted, of the characters with the
/// property `Emoji` or `Emoji_Component` in Unicode 17.0's
/// `emoji-data.txt`, above ASCII, whose digits, `#`, and `*` are emoji
/// only in a keycap sequence (refused by its U+FE0F and U+20E3); and
/// the blocks from U+1F000 to U+1FAFF, where every emoji from U+1F000
/// on is, and U+E0020 to U+E007F, the tags of flag sequences.
const EMOJI: &[(char, char)] = &[
    ('\u{a9}', '\u{a9}'),
    ('\u{ae}', '\u{ae}'),
    ('\u{200d}', '\u{200d}'),
    ('\u{203c}', '\u{203c}'),
    ('\u{2049}', '\u{2049}'),
    ('\u{20e3}', '\u{20e3}'),
    ('\u{2122}', '\u{2122}'),
    ('\u{2139}', '\u{2139}'),
    ('\u{2194}', '\u{2199}'),
    ('\u{21a9}', '\u{21aa}'),
    ('\u{231a}', '\u{231b}'),
    ('\u{2328}', '\u{2328}'),
    ('\u{23cf}', '\u{23cf}'),
    ('\u{23e9}', '\u{23f3}'),
    ('\u{23f8}', '\u{23fa}'),
    ('\u{24c2}', '\u{24c2}'),
    ('\u{25aa}', '\u{25ab}'),
    ('\u{25b6}', '\u{25b6}'),
    ('\u{25c0}', '\u{25c0}'),
    ('\u{25fb}', '\u{25fe}'),
    ('\u{2600}', '\u{2604}'),
    ('\u{260e}', '\u{260e}'),
    ('\u{2611}', '\u{2611}'),
    ('\u{2614}', '\u{2615}'),
    ('\u{2618}', '\u{2618}'),
    ('\u{261d}', '\u{261d}'),
    ('\u{2620}', '\u{2620}'),
    ('\u{2622}', '\u{2623}'),
    ('\u{2626}', '\u{2626}'),
    ('\u{262a}', '\u{262a}'),
    ('\u{262e}', '\u{262f}'),
    ('\u{2638}', '\u{263a}'),
    ('\u{2640}', '\u{2640}'),
    ('\u{2642}', '\u{2642}'),
    ('\u{2648}', '\u{2653}'),
    ('\u{265f}', '\u{2660}'),
    ('\u{2663}', '\u{2663}'),
    ('\u{2665}', '\u{2666}'),
    ('\u{2668}', '\u{2668}'),
    ('\u{267b}', '\u{267b}'),
    ('\u{267e}', '\u{267f}'),
    ('\u{2692}', '\u{2697}'),
    ('\u{2699}', '\u{2699}'),
    ('\u{269b}', '\u{269c}'),
    ('\u{26a0}', '\u{26a1}'),
    ('\u{26a7}', '\u{26a7}'),
    ('\u{26aa}', '\u{26ab}'),
    ('\u{26b0}', '\u{26b1}'),
    ('\u{26bd}', '\u{26be}'),
    ('\u{26c4}', '\u{26c5}'),
    ('\u{26c8}', '\u{26c8}'),
    ('\u{26ce}', '\u{26cf}'),
    ('\u{26d1}', '\u{26d1}'),
    ('\u{26d3}', '\u{26d4}'),
    ('\u{26e9}', '\u{26ea}'),
    ('\u{26f0}', '\u{26f5}'),
    ('\u{26f7}', '\u{26fa}'),
    ('\u{26fd}', '\u{26fd}'),
    ('\u{2702}', '\u{2702}'),
    ('\u{2705}', '\u{2705}'),
    ('\u{2708}', '\u{270d}'),
    ('\u{270f}', '\u{270f}'),
    ('\u{2712}', '\u{2712}'),
    ('\u{2714}', '\u{2714}'),
    ('\u{2716}', '\u{2716}'),
    ('\u{271d}', '\u{271d}'),
    ('\u{2721}', '\u{2721}'),
    ('\u{2728}', '\u{2728}'),
    ('\u{2733}', '\u{2734}'),
    ('\u{2744}', '\u{2744}'),
    ('\u{2747}', '\u{2747}'),
    ('\u{274c}', '\u{274c}'),
    ('\u{274e}', '\u{274e}'),
    ('\u{2753}', '\u{2755}'),
    ('\u{2757}', '\u{2757}'),
    ('\u{2763}', '\u{2764}'),
    ('\u{2795}', '\u{2797}'),
    ('\u{27a1}', '\u{27a1}'),
    ('\u{27b0}', '\u{27b0}'),
    ('\u{27bf}', '\u{27bf}'),
    ('\u{2934}', '\u{2935}'),
    ('\u{2b05}', '\u{2b07}'),
    ('\u{2b1b}', '\u{2b1c}'),
    ('\u{2b50}', '\u{2b50}'),
    ('\u{2b55}', '\u{2b55}'),
    ('\u{3030}', '\u{3030}'),
    ('\u{303d}', '\u{303d}'),
    ('\u{3297}', '\u{3297}'),
    ('\u{3299}', '\u{3299}'),
    ('\u{fe0f}', '\u{fe0f}'),
    ('\u{1f000}', '\u{1faff}'),
    ('\u{e0020}', '\u{e007f}'),
];

/// Whether `c` is an emoji, or may be drawn as one.
pub fn is_emoji(c: char) -> bool {
    EMOJI
        .binary_search_by(|&(first, last)| {
            if last < c {
                std::cmp::Ordering::Less
            } else if first > c {
                std::cmp::Ordering::Greater
            } else {
                std::cmp::Ordering::Equal
            }
        })
        .is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ranges_are_sorted_and_apart() {
        for pair in EMOJI.windows(2) {
            assert!(pair[0].0 <= pair[0].1, "{pair:?}");
            assert!((pair[0].1 as u32) + 1 < pair[1].0 as u32, "{pair:?}");
        }
    }

    #[test]
    fn emoji_and_symbols_drawn_as_emoji_are_told_from_symbols() {
        // Emoji by default; then text by default, but emoji on iOS;
        // then the parts of sequences.
        for c in "😀🌙⭐☕⏰⌛⚡❤☀☁✔⏱↔©™\u{fe0f}\u{20e3}\u{200d}\u{e0067}".chars()
        {
            assert!(is_emoji(c), "{c:?}");
        }
        for c in "✓★☆☾☽✗♪⚑%#*0Aa¥€∑⌘→京".chars() {
            assert!(!is_emoji(c), "{c:?}");
        }
    }
}
