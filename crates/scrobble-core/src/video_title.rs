//! Extracts possible artist and song names from uploaded video titles such as
//! `[4K | 60fps] aespa - Hold On Tight (Remix ver.) | 2023 Tokyo Dome`.
//!
//! Titles follow no standard, so this only proposes candidates. A caller must
//! confirm one against a music catalog before using it.

const MAX_CANDIDATES: usize = 8;
const MAX_COMPONENT_CHARS: usize = 100;

/// Returns `(artist, title)` guesses, most likely first.
pub fn video_title_candidates(title: &str) -> Vec<(String, String)> {
    let mut forward = Vec::new();
    let mut reversed = Vec::new();

    for segment in segments(title) {
        let parts = segment
            .split(" - ")
            .map(str::trim)
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>();
        for pair in parts.windows(2) {
            for left in quote_variants(pair[0]) {
                for right in quote_variants(pair[1]) {
                    push_pair(&mut forward, &left, &right);
                    push_pair(&mut reversed, &right, &left);
                }
            }
        }
    }

    let mut candidates = Vec::new();
    for candidate in forward.into_iter().chain(reversed) {
        if !candidates.contains(&candidate) {
            candidates.push(candidate);
        }
    }
    candidates.truncate(MAX_CANDIDATES);
    candidates
}

/// Splits the title into independent pieces, dropping bracketed tags,
/// hashtags, and normalizing dash and bar variants.
fn segments(title: &str) -> Vec<String> {
    let mut normalized = String::with_capacity(title.len());
    let mut closing = None;
    for character in title.chars() {
        if let Some(close) = closing {
            if character == close {
                closing = None;
                normalized.push_str(" | ");
            }
            continue;
        }
        closing = match character {
            '[' => Some(']'),
            '【' => Some('】'),
            '「' => Some('」'),
            '『' => Some('』'),
            '〔' => Some('〕'),
            _ => None,
        };
        if closing.is_some() {
            continue;
        }
        normalized.push(match character {
            '–' | '—' | '―' | '－' => '-',
            '｜' => '|',
            '，' => ',',
            _ => character,
        });
    }

    normalized
        .replace(" @ ", " | ")
        .replace(" / ", " | ")
        .split(['|', ','])
        .map(|segment| {
            segment
                .split_whitespace()
                .take_while(|word| !word.starts_with('#'))
                .collect::<Vec<_>>()
                .join(" ")
        })
        .filter(|segment| !segment.is_empty())
        .collect()
}

/// A quoted part is either a label such as `'COMEBACK'` before a name or the
/// name itself, as in `aespa - "Hold On Tight"`, so try both readings.
fn quote_variants(value: &str) -> Vec<String> {
    let mut variants = vec![strip_quoted(value, false)];
    let unquoted = strip_quoted(value, true);
    if !variants.contains(&unquoted) {
        variants.push(unquoted);
    }
    variants
}

/// Removes quoted parts, or with `keep_content` only their quote marks.
fn strip_quoted(value: &str, keep_content: bool) -> String {
    let mut result = String::with_capacity(value.len());
    let mut closing = None;
    for character in value.chars() {
        if let Some(close) = closing {
            if character == close {
                closing = None;
            } else if keep_content {
                result.push(character);
            }
            continue;
        }
        closing = match character {
            '\'' => Some('\''),
            '‘' => Some('’'),
            '"' => Some('"'),
            '“' => Some('”'),
            _ => None,
        };
        if closing.is_none() {
            result.push(character);
        }
    }
    // An unmatched quote was an apostrophe, as in "Eason's"; keep the original.
    if closing.is_some() {
        return value.trim().to_owned();
    }
    collapse(&result)
}

/// Removes parenthesized translations and version notes, such as
/// `ITZY (있지)` or `Hold On Tight (Remix ver.)`.
fn without_parentheses(value: &str) -> String {
    let mut result = String::with_capacity(value.len());
    let mut depth = 0_u32;
    for character in value.chars() {
        match character {
            '(' | '（' => depth += 1,
            ')' | '）' => depth = depth.saturating_sub(1),
            _ if depth == 0 => result.push(character),
            _ => {}
        }
    }
    collapse(&result)
}

fn push_pair(candidates: &mut Vec<(String, String)>, artist: &str, title: &str) {
    let artist = without_parentheses(artist);
    for title in [collapse(title), without_parentheses(title)] {
        if valid_component(&artist) && valid_component(&title) {
            candidates.push((artist.clone(), title));
        }
    }
}

fn valid_component(value: &str) -> bool {
    !value.is_empty()
        && value.chars().count() <= MAX_COMPONENT_CHARS
        && value.chars().any(char::is_alphanumeric)
}

fn collapse(value: &str) -> String {
    value.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn contains(title: &str, artist: &str, song: &str) -> bool {
        video_title_candidates(title).contains(&(artist.to_owned(), song.to_owned()))
    }

    #[test]
    fn finds_artist_and_song_inside_concert_video_titles() {
        let title = "[4K | 60fps] aespa - Hold On Tight (Remix ver.) | 2023 ‘SYNK : HYPER LINE’ at Tokyo Dome";
        let candidates = video_title_candidates(title);
        assert_eq!(
            candidates[0],
            ("aespa".to_owned(), "Hold On Tight (Remix ver.)".to_owned())
        );
        assert!(contains(title, "aespa", "Hold On Tight"));
    }

    #[test]
    fn tries_song_before_artist_when_a_show_lists_it_that_way() {
        assert!(contains(
            "Motto - ITZY (있지) [뮤직뱅크/Music Bank] | KBS 260529 방송",
            "ITZY",
            "Motto"
        ));
    }

    #[test]
    fn drops_quoted_labels_hashtags_and_translated_repeats() {
        let title =
            "'COMEBACK' RESCENE (리센느) - Pretty Girl #엠카운트다운 EP.936 | Mnet 260709 방송";
        assert_eq!(
            video_title_candidates(title)[0],
            ("RESCENE".to_owned(), "Pretty Girl".to_owned())
        );
        assert!(contains(
            "SHINee - Sherlock, 샤이니 - 셜록, Music Core 20120324",
            "SHINee",
            "Sherlock"
        ));
        assert!(contains(
            "陳奕迅 - 浮誇 @ Eason's Moving On Stage 1 2007 演唱會【1080P Live】",
            "陳奕迅",
            "浮誇"
        ));
    }

    #[test]
    fn keeps_a_quoted_song_name() {
        assert!(contains(
            "aespa - \"Hold On Tight\"",
            "aespa",
            "Hold On Tight"
        ));
        assert!(contains(
            "aespa - ‘Next Level’ (Live)",
            "aespa",
            "Next Level"
        ));
    }

    #[test]
    fn titles_without_an_artist_separator_have_no_candidates() {
        assert!(video_title_candidates("1 A.M Study Session 📚 [lofi hip hop]").is_empty());
        assert!(
            video_title_candidates("CHUNG HA 청하 | Digital Single [México] Music Video")
                .is_empty()
        );
    }
}
