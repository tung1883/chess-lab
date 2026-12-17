//! Comments, symbols and drawings (.cba). Layout, checked against every annotated game of
//! Mega Database 2024 (`tools/probe_cba.py`):
//!
//!   block: game number (3), 5 fixed bytes, entry count + 1 (2), block length (4), entries
//!   entry: move number (3), type (1), entry length (2), data
//!
//! The move number counts moves in the order the .cbg stores them, which is the order the
//! decoder creates tree nodes. 0xFFFFFF refers to the game as a whole.

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Note {
    Text { before: bool, language: u8, text: String },
    /// NAG codes: move quality, position evaluation, prefix.
    Symbols(Vec<u8>),
    /// (colour, square 0 = a1)
    Squares(Vec<(u8, u8)>),
    /// (colour, from, to)
    Arrows(Vec<(u8, u8, u8)>),
    /// A type this reader does not decode.
    Other(u8),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Annotation {
    /// Index of the move in storage order; `None` for the game as a whole.
    pub ply: Option<u32>,
    pub note: Note,
}

/// ChessBase counts squares from 1, file by file: a1, a2 … h8.
fn square(v: u8) -> Option<u8> {
    let i = v.checked_sub(1)?;
    (i < 64).then(|| i / 8 + i % 8 * 8)
}

/// Older databases store Latin-1, newer text is UTF-8.
fn text(bytes: &[u8]) -> String {
    let bytes = bytes.split(|&b| b == 0).next().unwrap_or(&[]);
    let decoded = match std::str::from_utf8(bytes) {
        Ok(s) => s.to_string(),
        Err(_) => bytes.iter().map(|&b| b as char).collect(),
    };
    // ChessBase's figurine characters, shown as piece letters
    decoded.chars().map(|c| match c {
        '\u{a2}' => 'K',
        '\u{a3}' => 'Q',
        '\u{a4}' => 'N',
        '\u{a5}' => 'B',
        '\u{a6}' => 'R',
        other => other,
    }).collect()
}

fn note(kind: u8, data: &[u8]) -> Note {
    match kind {
        0x02 | 0x82 if data.len() >= 2 => Note::Text { before: kind == 0x82, language: data[1], text: text(&data[2..]) },
        0x03 => Note::Symbols(data.iter().copied().filter(|&b| b != 0).collect()),
        0x04 => Note::Squares(data.chunks_exact(2).filter_map(|c| Some((c[0], square(c[1])?))).collect()),
        0x05 => Note::Arrows(data.chunks_exact(3).filter_map(|c| Some((c[0], square(c[1])?, square(c[2])?))).collect()),
        other => Note::Other(other),
    }
}

/// The annotations of game number `record` whose block starts at `offset`. Empty when there are
/// none; `None` when the block does not belong to that game or is damaged.
pub fn read(cba: &[u8], offset: usize, record: usize) -> Option<Vec<Annotation>> {
    if offset == 0 {
        return Some(Vec::new());
    }
    let be = |b: &[u8]| b.iter().fold(0usize, |v, &x| v << 8 | x as usize);
    let head = cba.get(offset..offset + 14)?;
    if be(&head[..3]) != record {
        return None;
    }
    let block = cba.get(offset..offset + be(&head[10..14]))?;
    let mut at = 14;
    let mut out = Vec::new();
    while at < block.len() {
        let entry = block.get(at..at + 6)?;
        let size = be(&entry[4..6]);
        if size < 6 {
            return None;
        }
        let data = block.get(at + 6..at + size)?;
        let ply = be(&entry[..3]) as u32;
        out.push(Annotation { ply: (ply != 0xFF_FFFF).then_some(ply), note: note(entry[3], data) });
        at += size;
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_block() {
        // game 63 of Mega 2024, as stored
        let mut cba = vec![0u8];
        cba.extend([0, 0, 63, 1, 0, 14, 14, 0, 0, 2, 0, 0, 0, 24]);
        cba.extend([0, 0, 14, 0x02, 0, 10, 0, 0, b'.', b'.']);
        let found = read(&cba, 1, 63).unwrap();
        assert_eq!(found, [Annotation { ply: Some(14), note: Note::Text { before: false, language: 0, text: "..".into() } }]);
        assert!(read(&cba, 1, 64).is_none());
        assert_eq!(square(1), Some(0)); // a1
        assert_eq!(square(9), Some(1)); // b1
    }
}
