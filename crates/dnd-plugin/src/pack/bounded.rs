//! Seekable ZIP buffer: ceilings apply to high-water length, including header backpatches.
use std::io::{self, Cursor, Seek, SeekFrom, Write};

pub(crate) struct BoundedCursor {
    inner: Cursor<Vec<u8>>,
    limit: u64,
}

impl BoundedCursor {
    pub(crate) fn new(limit: u64) -> Self {
        Self {
            inner: Cursor::new(Vec::new()),
            limit,
        }
    }
    pub(crate) fn into_inner(self) -> Vec<u8> {
        self.inner.into_inner()
    }
}

impl Write for BoundedCursor {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if bytes.is_empty() {
            return Ok(0);
        }
        let end = self
            .inner
            .position()
            .checked_add(bytes.len() as u64)
            .ok_or(io::ErrorKind::FileTooLarge)?;
        if end > self.limit {
            return Err(io::ErrorKind::FileTooLarge.into());
        }
        self.inner.write(bytes)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.inner.flush()
    }
}

impl Seek for BoundedCursor {
    fn seek(&mut self, position: SeekFrom) -> io::Result<u64> {
        let target = match position {
            SeekFrom::Start(n) => i128::from(n),
            SeekFrom::Current(n) => i128::from(self.inner.position()) + i128::from(n),
            SeekFrom::End(n) => self.inner.get_ref().len() as i128 + i128::from(n),
        };
        let target = u64::try_from(target).map_err(|_| io::ErrorKind::InvalidInput)?;
        if target > self.limit {
            return Err(io::ErrorKind::FileTooLarge.into());
        }
        self.inner.seek(SeekFrom::Start(target))
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
    use super::*;

    #[test]
    fn exact_write_limit_and_header_rewrites_do_not_double_charge() {
        let mut out = BoundedCursor::new(4);
        out.write_all(b"abcd").unwrap();
        assert_eq!(
            out.write(b"e").unwrap_err().kind(),
            io::ErrorKind::FileTooLarge
        );
        assert_eq!(out.stream_position().unwrap(), 4);
        out.rewind().unwrap();
        out.write_all(b"z").unwrap();
        assert_eq!(out.into_inner(), b"zbcd");
    }

    #[test]
    fn sparse_gaps_seek_origins_and_invalid_positions_respect_the_ceiling() {
        let mut out = BoundedCursor::new(4);
        out.seek(SeekFrom::Start(2)).unwrap();
        out.write_all(b"ab").unwrap();
        assert_eq!(out.seek(SeekFrom::End(-1)).unwrap(), 3);
        out.write_all(b"c").unwrap();
        assert_eq!(
            out.seek(SeekFrom::Current(1)).unwrap_err().kind(),
            io::ErrorKind::FileTooLarge
        );
        assert_eq!(
            out.seek(SeekFrom::Current(i64::MIN)).unwrap_err().kind(),
            io::ErrorKind::InvalidInput
        );
        assert_eq!(out.stream_position().unwrap(), 4);
        assert_eq!(out.into_inner(), b"\0\0ac");
    }

    #[test]
    fn position_overflow_and_empty_zero_budget_are_explicit() {
        let mut zero = BoundedCursor::new(0);
        zero.write_all(b"").unwrap();
        assert_eq!(
            zero.write(b"a").unwrap_err().kind(),
            io::ErrorKind::FileTooLarge
        );
        let mut huge = BoundedCursor::new(u64::MAX);
        huge.seek(SeekFrom::Start(u64::MAX)).unwrap();
        assert_eq!(huge.write(b"").unwrap(), 0);
        assert_eq!(
            huge.write(b"a").unwrap_err().kind(),
            io::ErrorKind::FileTooLarge
        );
        assert_eq!(
            huge.seek(SeekFrom::Current(i64::MAX)).unwrap_err().kind(),
            io::ErrorKind::InvalidInput
        );
        assert!(huge.into_inner().is_empty());
    }
}
