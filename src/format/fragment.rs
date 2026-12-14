//! Fragment formatters for positional selectors and regex matches with `-n`.

use super::{FormatOpts, Formatter, ansi, push_lossy};
use crate::Emit;
use regex::Regex;
use std::borrow::Cow;
use std::io::{self, Write};
use std::ops::Range;
use std::sync::LazyLock;
use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

static TERMINAL_MARKUP: LazyLock<Regex> = LazyLock::new(|| {
    // OSC 8 parameters and URI end before the next control character.
    Regex::new(r"\x1B\[[0-9:;]*m|\x1B\]8;[^\x00-\x1F\x7F;]*;[^\x00-\x1F\x7F]*(?:\x1B\\|\x07)")
        .expect("valid SGR and OSC 8 pattern")
});

pub struct FragmentFormatter {
    pub opts: FormatOpts,
    pub char_context: usize,
}

impl FragmentFormatter {
    pub fn new(opts: FormatOpts, char_context: usize) -> Self {
        Self { opts, char_context }
    }
}

impl Formatter for FragmentFormatter {
    fn write(&mut self, sink: &mut dyn Write, emit: &Emit) -> io::Result<()> {
        self.opts.widen_for_line(emit.line.no);
        let prefix = self.opts.prefix(emit.line.no);
        let bytes = &emit.line.bytes;
        let info = emit.match_info;
        let span = info.spans.first();
        let target = info
            .col
            .map(|col| col.saturating_sub(1))
            .or_else(|| span.map(|range| range.start))
            .unwrap_or(0)
            .min(bytes.len().saturating_sub(1));
        let window = context_window(target, self.char_context, bytes.len());

        write_fragment(
            sink,
            self.opts.color,
            &prefix,
            &bytes[window.clone()],
            span.map(|range| relative_span(range, &window)),
            prefix.len() + target - window.start,
        )
    }
}

pub(crate) struct GraphemeFragmentFormatter {
    pub opts: FormatOpts,
    pub context: usize,
}

impl Formatter for GraphemeFragmentFormatter {
    fn write(&mut self, sink: &mut dyn Write, emit: &Emit) -> io::Result<()> {
        self.opts.widen_for_line(emit.line.no);
        let prefix = self.opts.prefix(emit.line.no);
        let text = str::from_utf8(&emit.line.bytes)
            .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;

        let (visible, escapes) = visible_text(text);
        // Include the end offset so windows of any size map directly to byte slices.
        let boundaries: Vec<_> = visible
            .grapheme_indices(true)
            .map(|(offset, _)| offset)
            .chain(std::iter::once(visible.len()))
            .collect();
        let len = boundaries.len() - 1;
        let info = emit.match_info;
        let span = info.spans.first().map(|range| {
            visible_offset(range.start, &escapes)..visible_offset(range.end, &escapes)
        });
        let target = info
            .col
            .map(|col| col.saturating_sub(1))
            .or_else(|| {
                span.as_ref()
                    .map(|range| containing_grapheme(&boundaries, range.start))
            })
            .unwrap_or(0)
            .min(len.saturating_sub(1));
        let window = context_window(target, self.context, len);
        let window = boundaries[window.start]..boundaries[window.end];
        let highlight = span.filter(|range| !range.is_empty()).map(|range| {
            let start = containing_grapheme(&boundaries, range.start);
            let end = boundaries.partition_point(|&offset| offset < range.end);
            relative_span(&(boundaries[start]..boundaries[end]), &window)
        });
        let caret_offset = screen_width(&TERMINAL_MARKUP.replace_all(&prefix, ""), 0);
        let caret_offset = screen_width(&visible[window.start..boundaries[target]], caret_offset);
        let (fragment, highlight) = if window == (0..visible.len()) {
            let highlight = highlight.map(|range| {
                source_offset(range.start, &escapes, true)
                    ..source_offset(range.end, &escapes, false)
            });
            (text, highlight)
        } else {
            // A clipped window may omit one end of a style or hyperlink.
            (&visible[window], highlight)
        };

        write_fragment(
            sink,
            self.opts.color,
            &prefix,
            fragment.as_bytes(),
            highlight,
            caret_offset,
        )
    }
}

fn visible_text(text: &str) -> (Cow<'_, str>, Vec<Range<usize>>) {
    let escapes: Vec<_> = if text.contains('\x1b') {
        TERMINAL_MARKUP
            .find_iter(text)
            .map(|matched| matched.range())
            .collect()
    } else {
        Vec::new()
    };
    if escapes.is_empty() {
        return (Cow::Borrowed(text), escapes);
    }

    let mut visible = String::new();
    let mut start = 0;
    for escape in &escapes {
        visible.push_str(&text[start..escape.start]);
        start = escape.end;
    }
    visible.push_str(&text[start..]);
    (Cow::Owned(visible), escapes)
}

fn visible_offset(offset: usize, escapes: &[Range<usize>]) -> usize {
    let removed: usize = escapes
        .iter()
        .take_while(|escape| escape.start < offset)
        .map(|escape| escape.end.min(offset) - escape.start)
        .sum();
    offset - removed
}

fn source_offset(mut offset: usize, escapes: &[Range<usize>], after_escape: bool) -> usize {
    for escape in escapes {
        // Keep adjacent escape sequences outside the highlight.
        if escape.start > offset || (escape.start == offset && !after_escape) {
            break;
        }
        offset += escape.len();
    }
    offset
}

fn context_window(target: usize, context: usize, len: usize) -> Range<usize> {
    target.saturating_sub(context)..target.saturating_add(context).saturating_add(1).min(len)
}

fn containing_grapheme(boundaries: &[usize], offset: usize) -> usize {
    boundaries.partition_point(|&start| start <= offset) - 1
}

fn relative_span(span: &Range<usize>, window: &Range<usize>) -> Range<usize> {
    let relative = |offset: usize| offset.clamp(window.start, window.end) - window.start;
    relative(span.start)..relative(span.end)
}

fn screen_width(text: &str, column: usize) -> usize {
    let mut parts = text.split('\t');
    let mut column = column + parts.next().unwrap_or_default().width();
    for part in parts {
        column += 8 - column % 8 + part.width();
    }
    column
}

fn write_fragment(
    sink: &mut dyn Write,
    color: bool,
    prefix: &str,
    fragment: &[u8],
    highlight: Option<Range<usize>>,
    caret_offset: usize,
) -> io::Result<()> {
    let rendered = if let Some(span) = highlight.filter(|span| color && !span.is_empty()) {
        let mut out = String::new();
        push_lossy(&mut out, &fragment[..span.start]);
        out.push_str(ansi::INVERSE);
        push_lossy(&mut out, &fragment[span.clone()]);
        out.push_str(ansi::RESET);
        push_lossy(&mut out, &fragment[span.end..]);
        out
    } else {
        String::from_utf8_lossy(fragment).into_owned()
    };
    writeln!(sink, "{prefix}{rendered}")?;

    let caret = ansi::paint(color, ansi::GREEN, "^");
    writeln!(sink, "{:caret_offset$}{caret}", "")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Line, MatchInfo, Role};

    #[test]
    fn renders_fragment_with_caret_under_col() {
        let line = Line::new(1, b"abcdefghij".to_vec());
        let mi = MatchInfo {
            hit: true,
            col: Some(5),
            ..Default::default()
        };
        let emit = Emit {
            line: &line,
            role: Role::Target,
            match_info: &mi,
        };
        let opts = FormatOpts {
            show_line_numbers: true,
            show_filename: false,
            filename: None,
            color: false,
            target_marker: false,
            line_number_width: 4,
        };
        let mut f = FragmentFormatter::new(opts, 2);
        let mut buf: Vec<u8> = Vec::new();
        f.write(&mut buf, &emit).unwrap();
        let s = String::from_utf8(buf).unwrap();
        // Fragment: col=5 with context=2 → bytes [2..7] = "cdefg"
        // Caret at col 5 → offset 2 in fragment
        assert_eq!(s, "   1: cdefg\n        ^\n");
    }
}
