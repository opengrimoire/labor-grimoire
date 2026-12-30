//! One message on a stream: its length in four bytes, and then its bytes. The browser has the same form for the program
//! that it starts.

use std::io;

use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

/// Bytes in a message. The browser refuses a longer one from the program, and nothing here needs more.
pub const LARGEST: usize = 1_000_000;

/// A message that cannot go through.
#[derive(Debug, thiserror::Error)]
pub enum FrameError {
    /// The stream does not work or ended in the middle.
    #[error("the stream does not work: {0}")]
    Stream(#[from] io::Error),
    /// The message is longer than [`LARGEST`].
    #[error("a message has {0} bytes")]
    TooLarge(usize),
}

/// Reads one message, or nothing when the other side ended after the last one.
///
/// # Errors
///
/// Fails if the message is too long or does not come whole. The stream has no use after that.
pub async fn read(from: &mut (impl AsyncRead + Unpin)) -> Result<Option<Vec<u8>>, FrameError> {
    let mut length = [0; 4];
    if from.read(&mut length[..1]).await? == 0 {
        return Ok(None);
    }
    from.read_exact(&mut length[1..]).await?;
    let length = u32::from_ne_bytes(length);
    let size = usize::try_from(length).unwrap_or(usize::MAX);
    if size > LARGEST {
        return Err(FrameError::TooLarge(size));
    }
    // The memory grows with what really comes, and not with what the length promises.
    let mut bytes = Vec::new();
    from.take(u64::from(length)).read_to_end(&mut bytes).await?;
    if bytes.len() < size {
        return Err(io::Error::from(io::ErrorKind::UnexpectedEof).into());
    }
    Ok(Some(bytes))
}

/// Writes one message.
///
/// # Errors
///
/// Fails if the message is too long, and then nothing was written, or if the stream does not work.
pub async fn write(to: &mut (impl AsyncWrite + Unpin), bytes: &[u8]) -> Result<(), FrameError> {
    let length = u32::try_from(bytes.len()).unwrap_or(u32::MAX);
    if bytes.len() > LARGEST {
        return Err(FrameError::TooLarge(bytes.len()));
    }
    to.write_all(&length.to_ne_bytes()).await?;
    to.write_all(bytes).await?;
    Ok(to.flush().await?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn messages_come_as_they_were_written_and_then_the_end() {
        let mut stream = Vec::new();
        write(&mut stream, b"one").await.expect("a message");
        write(&mut stream, b"").await.expect("an empty message");
        let mut stream = stream.as_slice();
        assert_eq!(
            read(&mut stream).await.expect("one").as_deref(),
            Some(&b"one"[..])
        );
        assert_eq!(
            read(&mut stream).await.expect("two").as_deref(),
            Some(&b""[..])
        );
        assert!(read(&mut stream).await.expect("the end").is_none());
    }

    #[tokio::test]
    async fn a_message_that_is_cut_or_too_long_is_refused() {
        let cut = |bytes: &[u8]| bytes.to_vec();
        let mut whole = 5_u32.to_ne_bytes().to_vec();
        whole.extend_from_slice(b"hel");
        for bytes in [cut(&whole), cut(&whole[..2]), cut(&whole[..4])] {
            let result = read(&mut bytes.as_slice()).await;
            assert!(matches!(result, Err(FrameError::Stream(_))), "{bytes:?}");
        }
        let huge = u32::MAX.to_ne_bytes();
        assert!(matches!(
            read(&mut huge.as_slice()).await,
            Err(FrameError::TooLarge(_))
        ));

        let mut stream = Vec::new();
        let long = vec![b'a'; LARGEST + 1];
        assert!(matches!(
            write(&mut stream, &long).await,
            Err(FrameError::TooLarge(_))
        ));
        assert!(stream.is_empty());
    }
}
