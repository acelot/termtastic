use std::{
    io::{IsTerminal, stdout},
    ops::Range,
    sync::OnceLock,
};

use image::RgbaImage;
use mcoimg::{TEXT_PREFIX, decode_image, decode_text};
use ratatui_image::picker::Picker;

static PICKER: OnceLock<Picker> = OnceLock::new();

const MIN_TOKEN_LENGTH: usize = TEXT_PREFIX.len() + 6;

pub fn decode_images(text: &str) -> Vec<RgbaImage> {
    find_tokens(text, decode_image)
        .into_iter()
        .map(|(_, image)| image)
        .collect()
}

pub fn replace_images(text: &str, replace: &str) -> String {
    let tokens = find_tokens(text, decode_text);

    if tokens.is_empty() {
        return text.to_owned();
    }

    let mut result = String::with_capacity(text.len());
    let mut position = 0;

    for (range, _) in tokens {
        result.push_str(&text[position..range.start]);
        result.push_str(replace);
        position = range.end;
    }
    result.push_str(&text[position..]);

    result
}

fn find_tokens<T>(text: &str, mut parse: impl FnMut(&str) -> Option<T>) -> Vec<(Range<usize>, T)> {
    let mut tokens = Vec::new();
    let mut cursor = 0;

    while let Some(index) = text[cursor..].find(|c: char| !c.is_whitespace()) {
        let word_start = cursor + index;
        let word_end = text[word_start..]
            .find(char::is_whitespace)
            .map_or(text.len(), |index| word_start + index);
        let word = &text[word_start..word_end];

        let mut offset = 0;

        while let Some(index) = word[offset..].find(TEXT_PREFIX) {
            let start = offset + index;
            let rest = &word[start..];

            let mut consumed = 0;
            for end in (MIN_TOKEN_LENGTH..=rest.len())
                .rev()
                .filter(|&end| rest.is_char_boundary(end))
            {
                if let Some(parsed) = parse(&rest[..end]) {
                    tokens.push((word_start + start..word_start + start + end, parsed));
                    consumed = end;
                    break;
                }
            }

            offset = start + consumed.max(TEXT_PREFIX.len());
        }

        cursor = word_end;
    }

    tokens
}

pub fn init_picker() {
    let picker = if stdout().is_terminal() {
        Picker::from_query_stdio().unwrap_or_else(|error| {
            tracing::warn!("terminal image protocol detection failed: {error}; using halfblocks");
            Picker::halfblocks()
        })
    } else {
        Picker::halfblocks()
    };

    let _ = PICKER.set(picker);
}

pub fn picker() -> Option<&'static Picker> {
    PICKER.get()
}
