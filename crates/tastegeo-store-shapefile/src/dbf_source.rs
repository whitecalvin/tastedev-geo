//! Apply configured encoding before dbase reads descriptors, without modifying the source.
//! dbase 0.6.1's `new_with_encoding` sets the row decoder only after reading field names.
use std::io::{Read, Result, Seek, SeekFrom};

pub(super) struct DbfSource<T> {
    inner: T,
    code_page: u8,
}

impl<T> DbfSource<T> {
    pub(super) fn new(inner: T, encoding: super::ShapefileEncoding) -> Self {
        Self {
            inner,
            code_page: match encoding {
                super::ShapefileEncoding::Utf8 => 0xf0,
                super::ShapefileEncoding::Windows1252 | super::ShapefileEncoding::Iso8859_1 => 0x03,
                super::ShapefileEncoding::EucKr => 0x79,
            },
        }
    }
}

impl<T: Read + Seek> Read for DbfSource<T> {
    fn read(&mut self, buffer: &mut [u8]) -> Result<usize> {
        let start = self.inner.stream_position()?;
        let count = self.inner.read(buffer)?;
        if let Some(index) = 29_u64
            .checked_sub(start)
            .and_then(|n| usize::try_from(n).ok())
            && index < count
        {
            buffer[index] = self.code_page;
        }
        Ok(count)
    }
}

impl<T: Seek> Seek for DbfSource<T> {
    fn seek(&mut self, position: SeekFrom) -> Result<u64> {
        self.inner.seek(position)
    }
}
