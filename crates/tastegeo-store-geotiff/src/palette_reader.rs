//! An in-memory two-byte IFD overlay exposes palette indices to TIFF's Gray decoder.
//! Original files, compression, pixel bytes, strip/tile tables and `ColorMap` are untouched.
use std::collections::{BTreeMap, BTreeSet};
use std::io::{self, Read, Seek, SeekFrom};

pub(super) struct IndexedReader<R> {
    reader: R,
    replacements: BTreeMap<u64, u8>,
    position: u64,
}
impl<R: Read + Seek> IndexedReader<R> {
    pub fn new(mut reader: R) -> io::Result<Self> {
        let mut header = [0u8; 16];
        reader.read_exact(&mut header[..8])?;
        let little = match &header[..2] {
            b"II" => true,
            b"MM" => false,
            _ => return Err(io::ErrorKind::InvalidData.into()),
        };
        let word = |b: &[u8]| {
            let mut v = 0u64;
            if little {
                for (i, x) in b.iter().enumerate() {
                    v |= u64::from(*x) << (i * 8);
                }
            } else {
                for x in b {
                    v = (v << 8) | u64::from(*x);
                }
            }
            v
        };
        let big = match word(&header[2..4]) {
            42 => false,
            43 => true,
            _ => return Err(io::ErrorKind::InvalidData.into()),
        };
        let mut offset = if big {
            reader.read_exact(&mut header[8..])?;
            if word(&header[4..6]) != 8 || word(&header[6..8]) != 0 {
                return Err(io::ErrorKind::InvalidData.into());
            }
            word(&header[8..])
        } else {
            word(&header[4..8])
        };
        let (count_size, entry_size, pointer_size, value_at) =
            if big { (8, 20, 8, 12) } else { (2, 12, 4, 8) };
        let mut replacements = BTreeMap::new();
        let mut seen = BTreeSet::new();
        while offset != 0 {
            if seen.len() >= 64 || !seen.insert(offset) {
                return Err(io::ErrorKind::InvalidData.into());
            }
            reader.seek(SeekFrom::Start(offset))?;
            let mut count = [0u8; 8];
            reader.read_exact(&mut count[..count_size])?;
            let entries = usize::try_from(word(&count[..count_size]))
                .map_err(|_| io::ErrorKind::InvalidData)?;
            if entries > 4096 {
                return Err(io::ErrorKind::InvalidData.into());
            }
            let mut directory = vec![0u8; entries * entry_size + pointer_size];
            reader.read_exact(&mut directory)?;
            for (index, entry) in directory[..entries * entry_size]
                .chunks_exact(entry_size)
                .enumerate()
            {
                if word(&entry[..2]) == 262
                    && word(&entry[2..4]) == 3
                    && word(&entry[4..value_at]) == 1
                    && word(&entry[value_at..value_at + 2]) == 3
                {
                    let at = offset
                        .checked_add(
                            u64::try_from(count_size + index * entry_size + value_at)
                                .map_err(|_| io::ErrorKind::InvalidData)?,
                        )
                        .ok_or(io::ErrorKind::InvalidData)?;
                    replacements.insert(at, u8::from(little));
                    replacements.insert(at + 1, u8::from(!little));
                }
            }
            offset = word(&directory[entries * entry_size..]);
        }
        reader.seek(SeekFrom::Start(0))?;
        Ok(Self {
            reader,
            replacements,
            position: 0,
        })
    }
}
impl<R: Read> Read for IndexedReader<R> {
    fn read(&mut self, output: &mut [u8]) -> io::Result<usize> {
        let n = self.reader.read(output)?;
        let end = self
            .position
            .checked_add(n as u64)
            .ok_or(io::ErrorKind::InvalidData)?;
        for (&at, &byte) in self.replacements.range(self.position..end) {
            output
                [usize::try_from(at - self.position).map_err(|_| io::ErrorKind::InvalidData)?] =
                byte;
        }
        self.position = end;
        Ok(n)
    }
}
impl<R: Seek> Seek for IndexedReader<R> {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        self.position = self.reader.seek(to)?;
        Ok(self.position)
    }
}
