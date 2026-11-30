use std::{
    collections::{HashMap, VecDeque},
    fs::File,
    io::{BufRead, BufReader, Read, Seek, SeekFrom, Write},
    net::{TcpListener, TcpStream},
    path::{Path, PathBuf},
    sync::{
        Mutex, OnceLock,
        atomic::{AtomicU64, Ordering},
    },
    thread,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

const MAX_REGISTERED_PREVIEWS: usize = 32;
const STREAM_CHUNK_BYTES: usize = 64 * 1024;

struct PreviewServerState {
    port: u16,
    tokens: Mutex<PreviewTokenRegistry>,
}

#[derive(Default)]
struct PreviewTokenRegistry {
    map: HashMap<String, PathBuf>,
    order: VecDeque<String>,
}

impl PreviewTokenRegistry {
    fn insert(&mut self, token: String, path: PathBuf) {
        if self.map.contains_key(&token) {
            self.map.insert(token, path);
            return;
        }

        self.map.insert(token.clone(), path);
        self.order.push_back(token);

        while self.order.len() > MAX_REGISTERED_PREVIEWS {
            if let Some(evicted) = self.order.pop_front() {
                self.map.remove(&evicted);
            }
        }
    }

    fn get(&self, token: &str) -> Option<PathBuf> {
        self.map.get(token).cloned()
    }
}

static PREVIEW_SERVER: OnceLock<Result<PreviewServerState, String>> = OnceLock::new();
static TOKEN_COUNTER: AtomicU64 = AtomicU64::new(1);

pub fn register_preview_file(path: &Path) -> Result<String, String> {
    if !path.is_file() {
        return Err(format!("Recording file does not exist: {}", path.display()));
    }

    let metadata = std::fs::metadata(path)
        .map_err(|error| format!("Unable to inspect recording file: {error}"))?;
    if metadata.len() == 0 {
        return Err(
            "This recording file is empty (0 bytes) and cannot be previewed.".to_string(),
        );
    }

    let state = ensure_server()?;
    let token = next_token();
    let extension = path
        .extension()
        .and_then(|value| value.to_str())
        .map(|value| value.to_ascii_lowercase())
        .filter(|value| value.chars().all(|character| character.is_ascii_alphanumeric()))
        .unwrap_or_else(|| "mp4".to_string());
    let key = format!("{token}.{extension}");

    let mut registry = state
        .tokens
        .lock()
        .map_err(|_| "failed to lock preview server registry".to_string())?;
    registry.insert(key.clone(), path.to_path_buf());

    Ok(format!("http://127.0.0.1:{}/preview/{key}", state.port))
}

fn ensure_server() -> Result<&'static PreviewServerState, String> {
    PREVIEW_SERVER
        .get_or_init(start_server)
        .as_ref()
        .map_err(Clone::clone)
}

fn start_server() -> Result<PreviewServerState, String> {
    let listener = TcpListener::bind("127.0.0.1:0")
        .map_err(|error| format!("Failed to start local preview server: {error}"))?;
    let port = listener
        .local_addr()
        .map_err(|error| format!("Failed to inspect local preview server port: {error}"))?
        .port();

    thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            thread::spawn(move || {
                let _ = handle_connection(stream);
            });
        }
    });

    Ok(PreviewServerState {
        port,
        tokens: Mutex::new(PreviewTokenRegistry::default()),
    })
}

fn next_token() -> String {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let seq = TOKEN_COUNTER.fetch_add(1, Ordering::Relaxed);
    format!("{:x}-{:x}-{}", stamp, std::process::id(), seq)
}

fn handle_connection(mut stream: TcpStream) -> std::io::Result<()> {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(10)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(30)));

    let mut reader = BufReader::new(stream.try_clone()?);
    let mut request_line = String::new();
    if reader.read_line(&mut request_line)? == 0 {
        return Ok(());
    }

    let mut parts = request_line.split_whitespace();
    let method = parts.next().unwrap_or("");
    let raw_target = parts.next().unwrap_or("");

    let mut range_header: Option<String> = None;
    loop {
        let mut line = String::new();
        let bytes_read = reader.read_line(&mut line)?;
        if bytes_read == 0 || line == "\r\n" || line == "\n" {
            break;
        }
        if let Some((name, value)) = line.split_once(':') {
            if name.trim().eq_ignore_ascii_case("range") {
                range_header = Some(value.trim().to_string());
            }
        }
    }

    if method == "OPTIONS" {
        return write_empty_response(&mut stream, "204 No Content", None);
    }

    if method != "GET" && method != "HEAD" {
        return write_empty_response(&mut stream, "405 Method Not Allowed", None);
    }

    let target_path = raw_target.split('?').next().unwrap_or(raw_target);
    let Some(key) = target_path.strip_prefix("/preview/") else {
        return write_empty_response(&mut stream, "404 Not Found", None);
    };

    let path = {
        let Ok(state) = ensure_server() else {
            return write_empty_response(&mut stream, "500 Internal Server Error", None);
        };
        let Ok(registry) = state.tokens.lock() else {
            return write_empty_response(&mut stream, "500 Internal Server Error", None);
        };
        registry.get(key)
    };

    let Some(path) = path else {
        return write_empty_response(&mut stream, "404 Not Found", None);
    };

    let mut file = match File::open(&path) {
        Ok(file) => file,
        Err(_) => return write_empty_response(&mut stream, "404 Not Found", None),
    };
    let file_size = file.metadata()?.len();
    if file_size == 0 {
        return write_empty_response(&mut stream, "404 Not Found", None);
    }

    let content_type = content_type_for_path(&path);
    let head_only = method == "HEAD";

    if let Some(range_value) = range_header.as_deref() {
        match parse_byte_range(range_value, file_size) {
            Some((start, end)) => {
                let length = end - start + 1;
                let headers = format!(
                    "HTTP/1.1 206 Partial Content\r\n\
                     Content-Type: {content_type}\r\n\
                     Content-Length: {length}\r\n\
                     Content-Range: bytes {start}-{end}/{file_size}\r\n\
                     Accept-Ranges: bytes\r\n\
                     Access-Control-Allow-Origin: *\r\n\
                     Cache-Control: no-store\r\n\
                     Connection: close\r\n\r\n"
                );
                stream.write_all(headers.as_bytes())?;
                if !head_only {
                    stream_file_range(&mut file, &mut stream, start, length)?;
                }
                return Ok(());
            }
            None => {
                let extra = format!("Content-Range: bytes */{file_size}\r\n");
                return write_empty_response(
                    &mut stream,
                    "416 Range Not Satisfiable",
                    Some(&extra),
                );
            }
        }
    }

    let headers = format!(
        "HTTP/1.1 200 OK\r\n\
         Content-Type: {content_type}\r\n\
         Content-Length: {file_size}\r\n\
         Accept-Ranges: bytes\r\n\
         Access-Control-Allow-Origin: *\r\n\
         Cache-Control: no-store\r\n\
         Connection: close\r\n\r\n"
    );
    stream.write_all(headers.as_bytes())?;
    if !head_only {
        stream_file_range(&mut file, &mut stream, 0, file_size)?;
    }

    Ok(())
}

fn stream_file_range(
    file: &mut File,
    stream: &mut TcpStream,
    start: u64,
    mut remaining: u64,
) -> std::io::Result<()> {
    file.seek(SeekFrom::Start(start))?;
    let mut buffer = [0u8; STREAM_CHUNK_BYTES];

    while remaining > 0 {
        let to_read = remaining.min(buffer.len() as u64) as usize;
        let read = file.read(&mut buffer[..to_read])?;
        if read == 0 {
            break;
        }
        stream.write_all(&buffer[..read])?;
        remaining -= read as u64;
    }

    stream.flush()
}

fn write_empty_response(
    stream: &mut TcpStream,
    status: &str,
    extra_headers: Option<&str>,
) -> std::io::Result<()> {
    let extra = extra_headers.unwrap_or("");
    let response = format!(
        "HTTP/1.1 {status}\r\n\
         Content-Length: 0\r\n\
         Access-Control-Allow-Origin: *\r\n\
         {extra}\
         Connection: close\r\n\r\n"
    );
    stream.write_all(response.as_bytes())
}

fn parse_byte_range(header_value: &str, file_size: u64) -> Option<(u64, u64)> {
    if file_size == 0 {
        return None;
    }

    let spec = header_value.strip_prefix("bytes=")?.split(',').next()?.trim();
    let (start_str, end_str) = spec.split_once('-')?;

    if start_str.is_empty() {
        let suffix_len = end_str.parse::<u64>().ok()?;
        if suffix_len == 0 {
            return None;
        }
        let start = file_size.saturating_sub(suffix_len);
        return Some((start, file_size - 1));
    }

    let start = start_str.parse::<u64>().ok()?;
    if start >= file_size {
        return None;
    }

    let end = if end_str.is_empty() {
        file_size - 1
    } else {
        end_str.parse::<u64>().ok()?.min(file_size - 1)
    };

    if end < start {
        return None;
    }

    Some((start, end))
}

fn content_type_for_path(path: &Path) -> &'static str {
    match path
        .extension()
        .and_then(|value| value.to_str())
        .map(|value| value.to_ascii_lowercase())
        .as_deref()
    {
        Some("mp4") | Some("m4v") => "video/mp4",
        Some("mov") => "video/quicktime",
        Some("mkv") => "video/x-matroska",
        Some("webm") => "video/webm",
        _ => "application/octet-stream",
    }
}

#[cfg(test)]
mod tests {
    use super::{parse_byte_range, register_preview_file};
    use std::{
        fs,
        io::{Read, Write},
        net::TcpStream,
        time::{SystemTime, UNIX_EPOCH},
    };

    #[test]
    fn parses_standard_and_suffix_byte_ranges() {
        assert_eq!(parse_byte_range("bytes=0-99", 1000), Some((0, 99)));
        assert_eq!(parse_byte_range("bytes=100-", 1000), Some((100, 999)));
        assert_eq!(parse_byte_range("bytes=-50", 1000), Some((950, 999)));
        assert_eq!(parse_byte_range("bytes=0-5000", 1000), Some((0, 999)));
        assert_eq!(parse_byte_range("bytes=1000-", 1000), None);
        assert_eq!(parse_byte_range("bytes=200-100", 1000), None);
    }

    #[test]
    fn serves_full_and_partial_range_responses_over_http() {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let file_path = std::env::temp_dir().join(format!("record-screen-preview-{stamp}.mp4"));
        fs::write(&file_path, b"0123456789abcdef").expect("test media file should write");

        let url = register_preview_file(&file_path).expect("preview url should register");
        let without_scheme = url.strip_prefix("http://").expect("http url");
        let (host_port, req_path) = without_scheme.split_once('/').expect("url path");

        let mut stream = TcpStream::connect(host_port).expect("server should accept connection");
        let request = format!(
            "GET /{req_path} HTTP/1.1\r\nHost: {host_port}\r\nRange: bytes=4-9\r\nConnection: close\r\n\r\n"
        );
        stream
            .write_all(request.as_bytes())
            .expect("request should write");
        let mut response = String::new();
        stream
            .read_to_string(&mut response)
            .expect("response should read");

        let _ = fs::remove_file(&file_path);

        assert!(response.starts_with("HTTP/1.1 206 Partial Content\r\n"));
        assert!(response.contains("Content-Type: video/mp4\r\n"));
        assert!(response.contains("Content-Range: bytes 4-9/16\r\n"));
        assert!(response.ends_with("\r\n\r\n456789"));
    }
}
