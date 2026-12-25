use std::{error::Error, io::BufReader, sync::mpsc, thread, time::Duration};

use crate::core::connection;
use crate::core::logs::LogStream;
use crate::core::parser;
use crate::core::stats::{self, ContainerStats};
fn generate_raw_http_request(path: String) -> Vec<u8> {
    let request = format!(
        "{} HTTP/1.0\r\nHost:localhost\r\nConnection:close\r\n\r\n",
        path
    );
    return request.into_bytes();
}

pub fn get_containers() -> Result<Vec<parser::ContainerInfo>, Box<dyn Error>> {
    let get_containers_request =
        generate_raw_http_request("GET /containers/json?all=1".to_string());
    let mut socket_instance = connection::Socket::connect_to_socket()?;
    socket_instance.write_request(&get_containers_request)?;

    let mut response = socket_instance.read_response()?;
    let parsed_array = parser::parse_array(response)?;

    Ok(parsed_array)
}

pub fn set_container_running(id: &str, running: bool) -> Result<(), Box<dyn Error>> {
    let action = if running { "start" } else { "stop" };
    let request = generate_raw_http_request(format!("POST /containers/{id}/{action}"));
    let mut socket = connection::Socket::connect_to_socket()?;
    socket.write_request(&request)?;
    check_action_response(&socket.read_response()?)
}

fn check_action_response(response: &str) -> Result<(), Box<dyn Error>> {
    let status = response.lines().next().unwrap_or_default();
    // Docker returns 304 if the container is already in the requested state.
    if matches!(status.split_whitespace().nth(1), Some("204" | "304")) {
        return Ok(());
    }
    let message = response
        .split_once("\r\n\r\n")
        .and_then(|(_, body)| serde_json::from_str::<serde_json::Value>(body).ok())
        .and_then(|json| json["message"].as_str().map(str::to_owned))
        .unwrap_or_else(|| format!("Unexpected Docker response. {status}"));
    Err(message.into())
}

pub fn get_stats(id: String) -> mpsc::Receiver<Result<ContainerStats, String>> {
    let (tx, rx) = mpsc::sync_channel(1);
    thread::spawn(move || {
        let request = generate_raw_http_request(format!("GET /containers/{id}/stats?stream=true"));
        loop {
            let result: Result<(), Box<dyn Error>> = (|| {
                let mut socket = connection::Socket::connect_to_socket()?;
                socket
                    .socket_connection
                    .set_read_timeout(Some(Duration::from_secs(10)))?;
                socket.write_request(&request)?;
                let reader = BufReader::new(socket.socket_connection);
                stats::read_stream(reader, &tx)
            })();
            let message = match result {
                Ok(()) => return,
                Err(error) => error.to_string(),
            };
            if tx.send(Err(message)).is_err() {
                return;
            }
            thread::sleep(Duration::from_secs(5));
        }
    });
    rx
}

pub fn get_logs(id: &str) -> LogStream {
    let request = generate_raw_http_request(format!(
        "GET /containers/{id}/logs?stdout=true&stderr=true&follow=true&tail=200"
    ));
    LogStream::open(request)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_confirmed_actions_and_reports_docker_errors() {
        for reply in [
            "HTTP/1.0 204 No Content\r\n\r\n",
            "HTTP/1.0 304 Not Modified\r\n\r\n",
        ] {
            assert!(check_action_response(reply).is_ok());
        }
        let failed =
            "HTTP/1.0 500 Internal Server Error\r\n\r\n{\"message\":\"port already in use\"}";
        assert_eq!(
            check_action_response(failed).unwrap_err().to_string(),
            "port already in use"
        );
        assert!(check_action_response("").is_err());
    }
}
