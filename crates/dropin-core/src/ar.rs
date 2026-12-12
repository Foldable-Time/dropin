//! 最小的 ar(5) 读取器。
//!
//! .deb 只是一个 ar 归档，里面固定有 `debian-binary`、`control.tar.*`、
//! `data.tar.*`。这里不做解包，只返回每个成员的偏移和大小，真正的读取由
//! [`crate::deb`] 按需 seek。

use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};

#[derive(Debug, Clone)]
pub struct ArEntry {
    pub name: String,
    pub offset: u64,
    pub size: u64,
}

pub fn read_entries(file: &mut File) -> io::Result<Vec<ArEntry>> {
    let mut magic = [0u8; 8];
    file.read_exact(&mut magic)?;
    if &magic != b"!<arch>\n" {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "not an ar archive",
        ));
    }

    let mut entries = Vec::new();
    loop {
        let mut header = [0u8; 60];
        match file.read_exact(&mut header) {
            Ok(()) => {}
            Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => break,
            Err(e) => return Err(e),
        }

        if &header[58..60] != b"`\n" {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "corrupt ar member header",
            ));
        }

        let raw_name = String::from_utf8_lossy(&header[0..16]);
        let name = raw_name.trim_end().trim_end_matches('/').to_string();
        // GNU ar 的长文件名表，dpkg 不会生成，直接跳过。
        if name == "//" || name == "/" {
            let size = parse_size(&header)?;
            file.seek(SeekFrom::Current(size as i64 + (size % 2) as i64))?;
            continue;
        }

        let size = parse_size(&header)?;
        let offset = file.stream_position()?;
        entries.push(ArEntry { name, offset, size });
        file.seek(SeekFrom::Current(size as i64 + (size % 2) as i64))?;
    }

    Ok(entries)
}

fn parse_size(header: &[u8; 60]) -> io::Result<u64> {
    let raw = String::from_utf8_lossy(&header[48..58]);
    raw.trim()
        .parse::<u64>()
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "invalid ar member size"))
}
