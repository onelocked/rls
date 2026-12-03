use crate::entry::Entry;
use std::cmp::Ordering;

#[derive(Clone, Copy, Default)]
pub struct SortOptions {
    pub dirs_first: bool,
    pub case_sensitive: bool,
    pub natural: bool,
}

/// Sorts entries by name, optionally grouping directories first.
pub fn sort_entries(entries: &mut Vec<Entry>, options: SortOptions) {
    if entries.len() < 2 {
        return;
    }

    let any_foldable = !options.case_sensitive
        && entries
            .iter()
            .any(|entry| entry.name.chars().any(needs_fold));

    if options.case_sensitive || !any_foldable {
        entries.sort_unstable_by(|a, b| {
            group_cmp(a, b, options.dirs_first).then_with(|| {
                if options.natural {
                    natural_cmp(&a.name, &b.name)
                } else {
                    a.name.cmp(&b.name)
                }
            })
        });
    } else {
        let mut keyed: Vec<(Option<String>, Entry)> = entries
            .drain(..)
            .map(|entry| {
                // Most names are already lowercase; skip the owned key then.
                // `is_uppercase` misses titlecase letters, so compare mappings.
                let folded = entry
                    .name
                    .chars()
                    .any(needs_fold)
                    .then(|| entry.name.to_lowercase());
                (folded, entry)
            })
            .collect();
        keyed.sort_unstable_by(|(ka, a), (kb, b)| {
            let ka = ka.as_deref().unwrap_or(&a.name);
            let kb = kb.as_deref().unwrap_or(&b.name);
            group_cmp(a, b, options.dirs_first)
                .then_with(|| {
                    if options.natural {
                        natural_cmp(ka, kb)
                    } else {
                        ka.cmp(kb)
                    }
                })
                .then_with(|| a.name.cmp(&b.name))
        });
        entries.extend(keyed.into_iter().map(|(_, entry)| entry));
    }
}

fn needs_fold(c: char) -> bool {
    if c.is_ascii() {
        c.is_ascii_uppercase()
    } else {
        c.to_lowercase().next() != Some(c)
    }
}

fn group_cmp(a: &Entry, b: &Entry, dirs_first: bool) -> Ordering {
    if dirs_first {
        // Like `ls --group-directories-first`: directories stay first.
        b.metadata.is_dir.cmp(&a.metadata.is_dir)
    } else {
        Ordering::Equal
    }
}

/// Compares strings treating runs of ASCII digits as numbers of any length.
pub(crate) fn natural_cmp(a: &str, b: &str) -> Ordering {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    let (mut i, mut j) = (0, 0);

    while i < a.len() && j < b.len() {
        if a[i].is_ascii_digit() && b[j].is_ascii_digit() {
            let a_start = i;
            let b_start = j;
            while i < a.len() && a[i].is_ascii_digit() {
                i += 1;
            }
            while j < b.len() && b[j].is_ascii_digit() {
                j += 1;
            }
            let a_digits = trim_leading_zeros(&a[a_start..i]);
            let b_digits = trim_leading_zeros(&b[b_start..j]);
            let ordering = a_digits
                .len()
                .cmp(&b_digits.len())
                .then_with(|| a_digits.cmp(b_digits))
                // "01" sorts after "1" so equal values still have a stable order.
                .then_with(|| (i - a_start).cmp(&(j - b_start)));
            if ordering != Ordering::Equal {
                return ordering;
            }
        } else {
            // Compare whole UTF-8 sequences byte-wise; ASCII digits never
            // appear inside a multi-byte sequence.
            match a[i].cmp(&b[j]) {
                Ordering::Equal => {
                    i += 1;
                    j += 1;
                }
                other => return other,
            }
        }
    }

    (a.len() - i).cmp(&(b.len() - j))
}

fn trim_leading_zeros(digits: &[u8]) -> &[u8] {
    let first_non_zero = digits
        .iter()
        .position(|&digit| digit != b'0')
        .unwrap_or(digits.len());
    &digits[first_non_zero..]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(path: &str, is_dir: bool) -> Entry {
        Entry {
            name: path.to_string(),
            metadata: crate::entry::EntryMetadata {
                is_dir,
                ..Default::default()
            },
        }
    }

    fn names(entries: &[Entry]) -> Vec<&str> {
        entries.iter().map(|entry| entry.name.as_str()).collect()
    }

    #[test]
    fn natural_order_handles_long_digit_runs_and_leading_zeros() {
        assert_eq!(natural_cmp("file2", "file10"), Ordering::Less);
        assert_eq!(
            natural_cmp("v123456789012345678901234", "v99999999999999999999999"),
            Ordering::Greater
        );
        assert_eq!(natural_cmp("a1", "a01"), Ordering::Less);
        assert_eq!(natural_cmp("a", "a1"), Ordering::Less);
        assert_eq!(natural_cmp("x9y", "x9y"), Ordering::Equal);
    }

    #[test]
    fn dirs_first_and_case_insensitivity_compose() {
        let mut entries = vec![
            entry("b.txt", false),
            entry("dir", true),
            entry("File10", false),
            entry("file2", false),
        ];
        let options = SortOptions {
            dirs_first: true,
            natural: true,
            ..Default::default()
        };
        sort_entries(&mut entries, options);
        assert_eq!(names(&entries), ["dir", "b.txt", "file2", "File10"]);
    }

    #[test]
    fn case_insensitive_folds_titlecase() {
        // U+1F88 is titlecase: `is_uppercase` is false, but it lowercases to
        // U+1F80, which must sort before U+1F81.
        let mut entries = vec![entry("ᾁ", false), entry("ᾈ", false)];
        sort_entries(&mut entries, SortOptions::default());
        assert_eq!(names(&entries), ["ᾈ", "ᾁ"]);
    }

    #[test]
    fn case_sensitive_sorts_by_raw_name() {
        let mut entries = vec![entry("b", false), entry("A", false), entry("a", false)];
        let options = SortOptions {
            case_sensitive: true,
            ..Default::default()
        };
        sort_entries(&mut entries, options);
        assert_eq!(names(&entries), ["A", "a", "b"]);
    }
}
