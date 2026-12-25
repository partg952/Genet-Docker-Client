use std::{
    error::Error,
    io::{self, BufRead, BufReader, Read},
    net::Shutdown,
    os::unix::net::UnixStream,
    sync::{Arc, Mutex, mpsc},
    thread,
};

use super::connection::{Socket, read_stream_headers};

pub struct LogStream {
    pub receiver: mpsc::Receiver<Result<String, String>>,
    socket: Arc<Mutex<Option<UnixStream>>>,
}

impl Drop for LogStream {
    fn drop(&mut self) {
        // An idle container may never write again to wake a blocked reader.
        if let Some(socket) = self.socket.lock().unwrap().take() {
            let _ = socket.shutdown(Shutdown::Both);
        }
    }
}

impl LogStream {
    pub fn open(request: Vec<u8>) -> Self {
        let (tx, receiver) = mpsc::sync_channel(512);
        let socket = Arc::new(Mutex::new(None));
        let active = Arc::downgrade(&socket);
        thread::spawn(move || {
            let result: Result<(), Box<dyn Error>> = (|| {
                let mut connection = Socket::connect_to_socket()?;
                if let Some(active) = active.upgrade() {
                    *active.lock().unwrap() = Some(connection.socket_connection.try_clone()?);
                } else {
                    return Ok(());
                }
                connection.write_request(&request)?;
                read_logs(BufReader::new(connection.socket_connection), |line| {
                    tx.send(Ok(line)).is_ok()
                })
            })();
            if let Err(error) = result {
                let _ = tx.send(Err(error.to_string()));
            }
        });
        Self { receiver, socket }
    }
}

fn read_logs(
    mut reader: impl BufRead,
    mut emit: impl FnMut(String) -> bool,
) -> Result<(), Box<dyn Error>> {
    let content_type = read_stream_headers(&mut reader)?;
    // Older Docker versions use raw-stream for both formats.
    let framed = content_type.starts_with("application/vnd.docker.multiplexed-stream")
        || matches!(reader.fill_buf()?.first(), Some(1 | 2 | 3));
    let mut pending = [Vec::new(), Vec::new()];
    if framed {
        loop {
            let mut header = [0; 8];
            if reader.read(&mut header[..1])? == 0 {
                break;
            }
            reader.read_exact(&mut header[1..])?;
            if !matches!(header[0], 1..=3) || header[1..4] != [0; 3] {
                return Err("Invalid Docker log frame".into());
            }
            let length = u32::from_be_bytes(header[4..].try_into()?) as u64;
            let mut payload = reader.by_ref().take(length);
            let partial = &mut pending[usize::from(header[0] == 2)];
            if !read_lines(&mut payload, partial, &mut emit)? {
                return Ok(());
            }
            if payload.limit() != 0 {
                return Err("Incomplete Docker log frame".into());
            }
        }
    } else if !read_lines(&mut reader, &mut pending[0], &mut emit)? {
        return Ok(());
    }
    for partial in pending {
        if !partial.is_empty() && !emit(String::from_utf8_lossy(&partial).into_owned()) {
            break;
        }
    }
    Ok(())
}

fn read_lines(
    reader: &mut impl BufRead,
    partial: &mut Vec<u8>,
    emit: &mut impl FnMut(String) -> bool,
) -> io::Result<bool> {
    while reader.read_until(b'\n', partial)? != 0 {
        if partial.last() != Some(&b'\n') {
            break;
        }
        partial.pop();
        if partial.last() == Some(&b'\r') {
            partial.pop();
        }
        if !emit(String::from_utf8_lossy(partial).into_owned()) {
            return Ok(false);
        }
        partial.clear();
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(stream: u8, payload: &[u8]) -> Vec<u8> {
        let mut bytes = vec![stream, 0, 0, 0];
        bytes.extend_from_slice(&(payload.len() as u32).to_be_bytes());
        bytes.extend_from_slice(payload);
        bytes
    }

    #[test]
    fn raw_terminal_lines_arrive_before_eof() {
        let mut reader = &b"HTTP/1.0 200 OK\r\nContent-Type: application/vnd.docker.raw-stream\r\n\r\nready\r\nnext"[..];
        read_logs(&mut reader, |line| {
            assert_eq!(line, "ready");
            false
        })
        .unwrap();
        assert_eq!(reader, b"next");
    }

    #[test]
    fn joins_split_utf8_and_keeps_stdout_and_stderr_separate() {
        let mut response =
            b"HTTP/1.0 200 OK\r\nContent-Type: application/vnd.docker.raw-stream\r\n\r\n".to_vec();
        response.extend(frame(1, b"hello \xe2"));
        response.extend(frame(2, b"warning\n"));
        response.extend(frame(1, b"\x9c\x93\n\nlast"));
        let mut lines = Vec::new();
        read_logs(BufReader::with_capacity(2, &response[..]), |line| {
            lines.push(line);
            true
        })
        .unwrap();
        assert_eq!(lines, ["warning", "hello ✓", "", "last"]);
    }

    #[test]
    fn rejects_http_errors_and_truncated_frames() {
        let mut response = b"HTTP/1.0 200 OK\r\n\r\n".to_vec();
        response.extend(frame(1, b"partial"));
        response.pop();
        assert!(read_logs(&response[..], |_| true).is_err());
        assert!(read_logs(&b"HTTP/1.0 404 Not Found\r\n\r\n"[..], |_| true).is_err());
    }
}
