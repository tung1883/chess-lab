//! Fixed-size records: game headers (.cbh), players (.cbp) and tournaments (.cbt).

pub const HEADER_RECORD: usize = 46;

#[derive(Clone, Copy)]
pub struct Header<'a>(pub &'a [u8]);

fn be3(b: &[u8]) -> u32 {
    (b[0] as u32) << 16 | (b[1] as u32) << 8 | b[2] as u32
}

impl Header<'_> {
    pub fn is_game(&self) -> bool { self.0[0] & 0x01 != 0 }
    pub fn is_deleted(&self) -> bool { self.0[0] & 0x80 != 0 }
    pub fn annotation_offset(&self) -> usize { u32::from_be_bytes(self.0[5..9].try_into().unwrap()) as usize }
    pub fn game_offset(&self) -> usize { u32::from_be_bytes(self.0[1..5].try_into().unwrap()) as usize }
    pub fn white_id(&self) -> u32 { be3(&self.0[9..12]) }
    pub fn black_id(&self) -> u32 { be3(&self.0[12..15]) }
    pub fn tournament_id(&self) -> u32 { be3(&self.0[15..18]) }
    /// (year, month, day); 0 means unknown.
    pub fn date(&self) -> (u16, u8, u8) {
        let v = be3(&self.0[24..27]);
        (((v & 0xFF_FE00) >> 9) as u16, ((v & 0x1E0) >> 5) as u8, (v & 0x1F) as u8)
    }
    pub fn result(&self) -> GameResult {
        match self.0[27] {
            2 => GameResult::White,
            1 => GameResult::Draw,
            0 => GameResult::Black,
            _ => GameResult::Unknown,
        }
    }
    pub fn round(&self) -> (u8, u8) { (self.0[29], self.0[30]) }
    pub fn white_elo(&self) -> u16 { u16::from_be_bytes([self.0[31], self.0[32]]) }
    pub fn black_elo(&self) -> u16 { u16::from_be_bytes([self.0[33], self.0[34]]) }
    /// ECO as 0..=499 (A00..E99).
    pub fn eco(&self) -> Option<u16> {
        let i = u16::from_be_bytes([self.0[35], self.0[36]]) >> 7;
        (1..=500).contains(&i).then(|| i - 1)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GameResult { White, Draw, Black, Unknown }

impl GameResult {
    pub fn pgn(self) -> &'static str {
        match self {
            GameResult::White => "1-0",
            GameResult::Draw => "1/2-1/2",
            GameResult::Black => "0-1",
            GameResult::Unknown => "*",
        }
    }
}

pub fn eco_name(eco: u16) -> String {
    format!("{}{:02}", (b'A' + (eco / 100) as u8) as char, eco % 100)
}

fn text(bytes: &[u8]) -> String {
    let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    String::from_utf8_lossy(&bytes[..end]).into_owned()
}

fn record(file: &[u8], id: u32, size: usize) -> Option<&[u8]> {
    let start = match file.get(0x18)? {
        4 => 32,
        0 => 28,
        _ => return None,
    } + id as usize * size;
    file.get(start..start + size)
}

/// "Last, First"
pub fn player_name(cbp: &[u8], id: u32) -> String {
    match record(cbp, id, 67) {
        Some(r) => match (text(&r[9..39]), text(&r[39..59])) {
            (last, first) if first.is_empty() => last,
            (last, first) => format!("{last}, {first}"),
        },
        None => ", ".into(),
    }
}

/// (title, place)
pub fn tournament(cbt: &[u8], id: u32) -> (String, String) {
    match record(cbt, id, 99) {
        Some(r) => (text(&r[9..49]), text(&r[49..79])),
        None => Default::default(),
    }
}
