# 🐾 Genet — A Lightweight Docker Client Built in Rust

Genet is a native desktop client for Docker Engine. Search containers, start or stop them, and watch logs and resource usage side by side. Genet uses Rust and `egui` and connects directly to Docker over a Unix socket.

![Genet showing a searchable container list, live logs, and resource usage for a running container](assets/screenshots/genet-overview.png)

*Preview with sample containers, logs, and statistics.*

## Download

Genet needs a Linux or macOS desktop, a running Docker Engine, and access to its Unix socket.

The [v0.1.0 release](https://github.com/partg952/Genet-Docker-Client/releases/tag/v0.1.0) carries an archive per platform: `genet-v0.1.0-linux-x86_64.tar.gz` for Linux x86-64, and `genet-v0.1.0-macos-arm64.tar.gz` or `genet-v0.1.0-macos-x86_64.tar.gz` for macOS on Apple silicon or Intel.

One line installs the right archive for your machine, unpacks it into `~/.local/bin` and starts it.

Linux x86-64:

```sh
mkdir -p ~/.local/bin && curl -L https://github.com/partg952/Genet-Docker-Client/releases/download/v0.1.0/genet-v0.1.0-linux-x86_64.tar.gz | tar -xz -C ~/.local/bin && genet
```

macOS, Apple silicon or Intel. `uname -m` prints `arm64` on Apple silicon and `x86_64` on Intel, which are the two macOS archive names, so one line covers both:

```sh
mkdir -p ~/.local/bin && curl -L https://github.com/partg952/Genet-Docker-Client/releases/download/v0.1.0/genet-v0.1.0-macos-$(uname -m).tar.gz | tar -xz -C ~/.local/bin && genet
```

curl does not set the quarantine flag, so Gatekeeper does not stop it. A download through a browser would: the archives are not notarised, so that route needs right-click then **Open**.

## Quick start

To build from source, install a recent stable Rust toolchain with Cargo.

```sh
git clone https://github.com/partg952/Genet-Docker-Client.git
cd Genet-Docker-Client
cargo run --locked
```

If Genet can’t load containers, check that Docker is running and that your account can access the socket. Genet looks for the socket in this order: `DOCKER_HOST` when it names a `unix://` path, then `~/.docker/run/docker.sock` when that file exists, then `/var/run/docker.sock`. On macOS that second path is Docker Desktop’s own socket, so it works as soon as Docker Desktop is running. If you would rather keep the classic path, turn on **Settings → Advanced → Allow the default Docker socket to be used** in Docker Desktop, which creates the `/var/run/docker.sock` symlink. Click **Refresh** after restoring access.

Run the parser tests with `cargo test --locked`. They use sample responses and run without a Docker daemon.

## Using Genet

- **Containers** groups containers by state. Search by name, image, or ID prefix. Docker events update the list when containers start or stop.
- **Logs** shows stdout and stderr. Scroll up to pause automatic scrolling, then turn on **Follow** to jump back to the newest line. **Copy logs** copies the lines in memory.
- **Details** shows the image, command, state, and short ID. Use **Copy ID** for the full ID. The panel also contains the **Start** and **Stop** controls.
- **Live stats** appears in Details for a running container. It shows CPU usage, memory usage and limit, cumulative network traffic and disk I/O, and PID count.

### Log history

Selecting a container loads its last 200 log lines from Docker and follows new output. Genet keeps up to 1,000 lines in memory. **Clear** empties the current view while new output continues to arrive.

Docker retains its history. Selecting the container again, reconnecting, or restarting it can bring back lines from earlier runs of the same container.

---

## How Genet Talks To Docker

Genet sends raw HTTP requests over Docker's Unix socket:

```http
GET /containers/json?all=1 HTTP/1.0
GET /events HTTP/1.0
GET /containers/{id}/logs?stdout=true&stderr=true&follow=true&tail=200 HTTP/1.0
GET /containers/{id}/stats?stream=true HTTP/1.0
POST /containers/{id}/start HTTP/1.0
POST /containers/{id}/stop HTTP/1.0
```

Docker responds with:

- JSON for container list queries
- Newline-delimited JSON for Docker events
- Plain text for terminal logs or multiplexed stdout/stderr frames for other containers
- A stream of JSON samples for container stats

The UI thread polls channels in `update()`, so Docker streams can keep running in background threads while the interface stays responsive.

---

## Why Genet Exists

Most Docker GUIs sit on top of the Docker CLI or high-level SDKs. Genet talks to the Docker Engine API directly, which makes it useful as both a real desktop tool and a systems-learning project.

The interesting parts are:

- Raw HTTP over Unix sockets
- Streaming Docker endpoints
- Manual log frame parsing
- Event-driven UI updates
- Rust channels for thread-to-UI communication

---

## Technology Stack

- Rust
- egui / eframe
- serde / serde_json
- Unix sockets
- mpsc channels
- Docker Engine API

---

## Roadmap

- Restart containers
- Container inspect view
- Image and volume management
- Multi-host support
- Windows named-pipe support

---

## Author

Built by **Parth Sharma** as a deep systems project exploring concurrency, networking, streaming APIs, GUI state synchronization, and Docker internals.
