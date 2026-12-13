//! Internal read-only explorer. All permissions come from the live catalog.
mod snapshot;

use std::{
    io::{self, Read, Write},
    net::{TcpListener, TcpStream},
    time::Duration,
};

fn response<'a>(path: &str, catalog: &'a str) -> (&'static str, &'static str, &'a str) {
    match path {
        "/" => (
            "200 OK",
            "text/html; charset=utf-8",
            include_str!("../web/index.html"),
        ),
        "/rules.js" => (
            "200 OK",
            "text/javascript; charset=utf-8",
            include_str!("../web/rules.js"),
        ),
        "/app.js" => (
            "200 OK",
            "text/javascript; charset=utf-8",
            include_str!("../web/app.js"),
        ),
        "/style.css" => (
            "200 OK",
            "text/css; charset=utf-8",
            include_str!("../web/style.css"),
        ),
        "/api/catalog" => ("200 OK", "application/json; charset=utf-8", catalog),
        "/health" => ("200 OK", "text/plain; charset=utf-8", "ok\n"),
        _ => ("404 Not Found", "text/plain; charset=utf-8", "not found\n"),
    }
}

fn serve(mut stream: TcpStream, catalog: &str) -> io::Result<()> {
    stream.set_read_timeout(Some(Duration::from_secs(3)))?;
    stream.set_write_timeout(Some(Duration::from_secs(5)))?;
    let mut header = Vec::new();
    let mut buffer = [0; 1024];
    while !header.windows(4).any(|w| w == b"\r\n\r\n") {
        let n = stream.read(&mut buffer)?;
        if n == 0 || header.len() + n > 8192 {
            return Ok(());
        }
        header.extend_from_slice(&buffer[..n]);
    }
    let request = String::from_utf8_lossy(&header);
    let mut line = request.lines().next().unwrap_or("").split_whitespace();
    let method = line.next().unwrap_or("");
    let path = line.next().unwrap_or("").split('?').next().unwrap_or("");
    let (status, mime, body) = if method == "GET" || method == "HEAD" {
        response(path, catalog)
    } else {
        (
            "405 Method Not Allowed",
            "text/plain; charset=utf-8",
            "GET or HEAD only\n",
        )
    };
    write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Type: {mime}\r\nContent-Length: {}\r\nConnection: close\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nContent-Security-Policy: default-src 'self'; script-src 'self'; style-src 'self'; img-src 'self' data:; object-src 'none'; base-uri 'none'; frame-ancestors 'none'\r\n\r\n",
        body.len()
    )?;
    if method != "HEAD" {
        stream.write_all(body.as_bytes())?;
    }
    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let port = match args.as_slice() {
        [] => 3030,
        [flag, value] if flag == "--port" => value.parse::<u16>()?,
        [flag] if flag == "--export-json" => {
            println!("{}", snapshot::catalog()?);
            return Ok(());
        }
        _ => return Err("usage: watad-explorer [--port PORT | --export-json]".into()),
    };
    let catalog = snapshot::catalog()?;
    let listener = TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, port))?;
    eprintln!(
        "Watad explorer: http://{} (Ctrl-C to stop)",
        listener.local_addr()?
    );
    // Local development tool: bounded reads and sequential requests keep the
    // server small. Catalog construction is done once, before accepting traffic.
    for stream in listener.incoming() {
        match stream {
            Ok(stream) => {
                if let Err(error) = serve(stream, &catalog) {
                    eprintln!("request: {error}");
                }
            }
            Err(error) => eprintln!("connection: {error}"),
        }
    }
    Ok(())
}
