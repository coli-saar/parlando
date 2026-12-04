//! Output shared by the Serde serializers and visitors.

use std::io;

/// Owns the output buffer while encoding JSON-shaped values.
pub(crate) struct Encoder {
    pub(crate) bytes: Vec<u8>,
}

impl Encoder {
    /// Begins a variable-length container whose count will be set after reading it.
    pub(crate) fn header(&mut self, marker: u8) -> io::Result<usize> {
        let start = self.bytes.len() + 1;
        io::Write::write_all(self, &[marker, 0, 0, 0, 0])?;
        Ok(start)
    }

    /// Writes the actual child or entry count into its reserved MessagePack header.
    pub(crate) fn finish(&mut self, start: usize, count: u32) {
        self.bytes[start..start + 4].copy_from_slice(&count.to_be_bytes());
    }
}

impl io::Write for Encoder {
    /// Appends to the in-memory buffer.
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.bytes.extend_from_slice(bytes);
        Ok(bytes.len())
    }

    /// Completes a write to the in-memory buffer.
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}
