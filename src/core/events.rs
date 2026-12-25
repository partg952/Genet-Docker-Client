use std::{
    io::{BufRead, BufReader},
    sync::mpsc,
    thread,
    time::Duration,
};

use super::{
    connection::read_stream_headers, long_connection::EventsSocket, parser::ContainerInfo, requests,
};

#[derive(Debug)]
pub struct EventDetails {
    pub container_id: String,
}
#[derive(Debug)]
pub enum DockerEvents {
    StartContainer(EventDetails),
    StopContainer(EventDetails),
    Resync(Vec<ContainerInfo>),
}

fn convert_to_event(line: &str) -> Option<DockerEvents> {
    let event: serde_json::Value = serde_json::from_str(line).ok()?;
    if event["Type"]
        .as_str()
        .is_some_and(|kind| kind != "container")
    {
        return None;
    }
    let action = event["Action"]
        .as_str()
        .or_else(|| event["status"].as_str())?;
    let id = event["Actor"]["ID"]
        .as_str()
        .or_else(|| event["id"].as_str())?;
    if id.is_empty() {
        return None;
    }
    let details = EventDetails {
        container_id: id.to_owned(),
    };
    match action {
        "start" => Some(DockerEvents::StartContainer(details)),
        "stop" | "die" => Some(DockerEvents::StopContainer(details)),
        _ => None,
    }
}

pub fn watch_events() -> mpsc::Receiver<DockerEvents> {
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        loop {
            if let Ok(socket) = EventsSocket::connect() {
                let mut reader = BufReader::new(socket.socket_connection);
                if read_stream_headers(&mut reader).is_ok() {
                    // Catch changes between the initial list request and subscription,
                    // or while the daemon was disconnected.
                    if let Ok(containers) = requests::get_containers() {
                        if tx.send(DockerEvents::Resync(containers)).is_err() {
                            return;
                        }
                    }
                    for line in reader.lines() {
                        let Ok(line) = line else { break };
                        if let Some(event) = convert_to_event(&line) {
                            if tx.send(event).is_err() {
                                return;
                            }
                        }
                    }
                }
            }
            thread::sleep(Duration::from_secs(2));
        }
    });
    rx
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_current_and_legacy_container_events() {
        let start = r#"{"Type":"container","Action":"start","Actor":{"ID":"abc"}}"#;
        let stop = r#"{"status":"stop","id":"abc"}"#;
        let die = r#"{"Type":"container","Action":"die","Actor":{"ID":"abc"}}"#;
        assert!(
            matches!(convert_to_event(start), Some(DockerEvents::StartContainer(d)) if d.container_id == "abc")
        );
        for line in [stop, die] {
            assert!(
                matches!(convert_to_event(line), Some(DockerEvents::StopContainer(d)) if d.container_id == "abc")
            );
        }
    }

    #[test]
    fn ignores_unrelated_or_incomplete_events() {
        for line in [
            r#"{"Type":"service","Action":"start","Actor":{"ID":"abc"}}"#,
            r#"{"Action":"start","Actor":{}}"#,
            r#"{"status":"stop","id":""}"#,
            "invalid",
        ] {
            assert!(convert_to_event(line).is_none());
        }
    }
}
