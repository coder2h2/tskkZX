pub fn verify_tskk_m(raw: &[u8]) -> bool {
    if raw.len() < 16 || &raw[0..8] != b"TSKKMGR\0" {
        return false;
    }
    let rb_len = u32::from_le_bytes(raw[8..12].try_into().unwrap()) as usize;
    let kt_len = u32::from_le_bytes(raw[12..16].try_into().unwrap()) as usize;
    raw.len() >= 16 + rb_len + kt_len && rb_len > 0 && kt_len > 0
}
