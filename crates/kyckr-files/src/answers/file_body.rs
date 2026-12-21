use std::fs::File;
use std::io::{Error, ErrorKind, Read, Seek, SeekFrom};

pub struct FileBody {
    file: File,
    remaining: u64,
}

impl FileBody {
    pub const PIECE_BYTES: usize = 64 * 1024;

    pub fn starting_at(mut file: File, start: u64, length: u64) -> Result<Self, Error> {
        file.seek(SeekFrom::Start(start))?;
        Ok(Self {
            file,
            remaining: length,
        })
    }

    #[must_use]
    pub fn remaining(&self) -> u64 {
        self.remaining
    }

    pub fn read_piece(&mut self) -> Result<Option<Vec<u8>>, Error> {
        self.next_piece()
    }

    fn next_piece(&mut self) -> Result<Option<Vec<u8>>, Error> {
        if self.remaining == 0 {
            return Ok(None);
        }
        let piece = self.read_some()?;
        self.remaining -= piece.len() as u64;
        Ok(Some(piece))
    }

    fn read_some(&mut self) -> Result<Vec<u8>, Error> {
        let wanted = usize::try_from(self.remaining)
            .map_or(Self::PIECE_BYTES, |left| left.min(Self::PIECE_BYTES));
        let mut piece = vec![0; wanted];
        let count = self.file.read(&mut piece)?;
        piece.truncate(count);
        Self::check_not_short(piece)
    }

    fn check_not_short(piece: Vec<u8>) -> Result<Vec<u8>, Error> {
        if piece.is_empty() {
            return Err(Error::new(
                ErrorKind::UnexpectedEof,
                "the file became shorter while it was sent",
            ));
        }
        Ok(piece)
    }
}
