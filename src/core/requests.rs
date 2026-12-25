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

pub fn start_container(id: &String) -> Result<(), Box<dyn Error>> {
    let request_path = format!("POST /containers/{}/start", id);
    let start_container_request = generate_raw_http_request(request_path);
    let mut socket_instance = connection::Socket::connect_to_socket()?;
    socket_instance.write_request(&start_container_request)?;
    let response = socket_instance.read_response()?;
    Ok(())
}
pub fn stop_container(id: &String) -> Result<(), Box<dyn Error>> {
    let request_path = format!("POST /containers/{}/stop", id);
    let stop_container_request = generate_raw_http_request(request_path);
    let mut socket_instance = connection::Socket::connect_to_socket()?;
    socket_instance.write_request(&stop_container_request)?;
    Ok(())
}
pub fn restart_container(id: &String) -> Result<(), Box<dyn Error>> {
    stop_container(id)?;
    start_container(id)?;
    Ok(())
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
