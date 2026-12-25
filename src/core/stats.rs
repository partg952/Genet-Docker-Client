use std::{error::Error, io::BufRead, sync::mpsc::SyncSender};

use serde_json::Value;

#[derive(Debug)]
pub struct ContainerStats {
    pub cpu_percent: Option<f64>,
    pub memory: Option<u64>,
    pub memory_limit: Option<u64>,
    pub network: Option<(u64, u64)>,
    pub block_io: Option<(u64, u64)>,
    pub pids: Option<u64>,
}

fn cpu_percent(sample: &Value) -> Option<f64> {
    let current = &sample["cpu_stats"];
    let previous = &sample["precpu_stats"];
    let delta = |field: &str| {
        current[field]
            .as_u64()?
            .checked_sub(previous[field].as_u64()?)
    };
    let system = delta("system_cpu_usage")?;
    let usage = current["cpu_usage"]["total_usage"]
        .as_u64()?
        .checked_sub(previous["cpu_usage"]["total_usage"].as_u64()?)?;
    let cpus = current["online_cpus"]
        .as_u64()
        .filter(|&n| n > 0)
        .or_else(|| {
            current["cpu_usage"]["percpu_usage"]
                .as_array()
                .map(|v| v.len() as u64)
        })?;
    if system == 0 || cpus == 0 {
        return None;
    }
    Some(100.0 * usage as f64 / system as f64 * cpus as f64)
}

impl ContainerStats {
    fn from_sample(sample: &Value) -> Self {
        let memory = &sample["memory_stats"];
        let cache = &memory["stats"];
        let usage = memory["usage"].as_u64().map(|total| {
            let inactive = cache["total_inactive_file"]
                .as_u64()
                .or_else(|| cache["inactive_file"].as_u64())
                .filter(|&bytes| bytes < total)
                .unwrap_or(0);
            total - inactive
        });
        let network = sample["networks"].as_object().map(|interfaces| {
            interfaces.values().fold((0, 0), |(rx, tx), interface| {
                (
                    rx + interface["rx_bytes"].as_u64().unwrap_or_default(),
                    tx + interface["tx_bytes"].as_u64().unwrap_or_default(),
                )
            })
        });
        let block_io = sample["blkio_stats"]["io_service_bytes_recursive"]
            .as_array()
            .map(|entries| {
                let mut read = 0;
                let mut write = 0;
                for entry in entries {
                    let bytes = entry["value"].as_u64().unwrap_or_default();
                    match entry["op"].as_str() {
                        Some(op) if op.eq_ignore_ascii_case("read") => read += bytes,
                        Some(op) if op.eq_ignore_ascii_case("write") => write += bytes,
                        _ => {}
                    }
                }
                (read, write)
            });
        Self {
            cpu_percent: cpu_percent(sample),
            memory: usage,
            memory_limit: memory["limit"].as_u64().filter(|&limit| limit > 0),
            network,
            block_io,
            pids: sample["pids_stats"]["current"].as_u64(),
        }
    }
}

pub fn read_stream(
    mut reader: impl BufRead,
    tx: &SyncSender<Result<ContainerStats, String>>,
) -> Result<(), Box<dyn Error>> {
    super::connection::read_stream_headers(&mut reader)?;
    for sample in serde_json::Deserializer::from_reader(reader).into_iter::<Value>() {
        let stats = ContainerStats::from_sample(&sample?);
        if tx.send(Ok(stats)).is_err() {
            return Ok(());
        }
    }
    Err("Docker stats stream ended".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn aggregates_interfaces_and_devices_without_counting_totals_twice() {
        let stats = ContainerStats::from_sample(&json!({
            "cpu_stats": {"cpu_usage": {"total_usage": 400}, "system_cpu_usage": 1000, "online_cpus": 4},
            "precpu_stats": {"cpu_usage": {"total_usage": 100}, "system_cpu_usage": 200},
            "memory_stats": {"usage": 1024, "limit": 2048, "stats": {"inactive_file": 256}},
            "networks": {"eth0": {"rx_bytes": 10, "tx_bytes": 20}, "eth1": {"rx_bytes": 2, "tx_bytes": 4}},
            "blkio_stats": {"io_service_bytes_recursive": [
                {"op": "Read", "value": 5}, {"op": "read", "value": 2},
                {"op": "Write", "value": 9}, {"op": "Total", "value": 16}
            ]},
            "pids_stats": {"current": 6}
        }));
        assert_eq!(stats.cpu_percent, Some(150.0));
        assert_eq!(stats.memory, Some(768));
        assert_eq!(stats.memory_limit, Some(2048));
        assert_eq!(stats.network, Some((12, 24)));
        assert_eq!(stats.block_io, Some((7, 9)));
        assert_eq!(stats.pids, Some(6));
    }

    #[test]
    fn handles_missing_counters_and_legacy_cgroups() {
        let stats = ContainerStats::from_sample(&json!({
            "cpu_stats": {"cpu_usage": {"total_usage": 10, "percpu_usage": [5, 5]}, "system_cpu_usage": 50},
            "precpu_stats": {"cpu_usage": {"total_usage": 5}, "system_cpu_usage": 30},
            "memory_stats": {"usage": 100, "limit": 0, "stats": {"total_inactive_file": 20}}
        }));
        assert_eq!(stats.cpu_percent, Some(50.0));
        assert_eq!(stats.memory, Some(80));
        assert_eq!(stats.memory_limit, None);
        assert_eq!(stats.network, None);
        assert_eq!(stats.block_io, None);
        assert_eq!(ContainerStats::from_sample(&json!({})).cpu_percent, None);
    }

    #[test]
    fn reads_multiple_samples_and_rejects_http_errors() {
        let (tx, rx) = std::sync::mpsc::sync_channel(2);
        let response = b"HTTP/1.0 200 OK\r\nContent-Type: application/json\r\n\r\n{\"pids_stats\":{\"current\":1}}\n{\"pids_stats\":{\"current\":2}}\n";
        assert!(read_stream(&response[..], &tx).is_err());
        assert_eq!(rx.try_recv().unwrap().unwrap().pids, Some(1));
        assert_eq!(rx.try_recv().unwrap().unwrap().pids, Some(2));
        assert!(read_stream(&b"HTTP/1.0 404 Not Found\r\n\r\n"[..], &tx).is_err());
        assert!(rx.try_recv().is_err());
    }
}
