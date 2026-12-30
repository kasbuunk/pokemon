//! Human-readable labels for changed byte ranges, for the history diff
//! summary. The field table comes from the generation being edited.

use std::ops::Range;

/// A known field: its byte range in the file and its label.
pub type FieldSpan = (Range<usize>, String);

/// All labels of known field spans overlapping `range`, in file order,
/// deduplicated. Empty when the range touches no known field.
pub fn labels_for(table: &[FieldSpan], range: &Range<usize>) -> Vec<String> {
    let mut labels: Vec<String> = Vec::new();
    for (span, label) in table {
        if span.start < range.end && range.start < span.end && !labels.contains(label) {
            labels.push(label.clone());
        }
    }
    labels
}

/// One display line per changed range: `0xAAAA..0xBBBB (N bytes): L, L`
/// with `unlabeled` as the fallback for unknown spans.
pub fn describe(table: &[FieldSpan], ranges: &[Range<usize>]) -> Vec<String> {
    ranges
        .iter()
        .map(|range| {
            let labels = labels_for(table, range);
            let what = if labels.is_empty() {
                "unlabeled".to_owned()
            } else {
                labels.join(", ")
            };
            let len = range.len();
            let plural = if len == 1 { "" } else { "s" };
            format!(
                "0x{:04X}..0x{:04X} ({len} byte{plural}): {what}",
                range.start, range.end
            )
        })
        .collect()
}
