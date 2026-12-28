# 🐾 Genet — A Lightweight Docker Client Built in Rust

Genet is a native desktop client for Docker Engine on Linux and macOS. Search containers, start or stop them, and watch logs and resource usage side by side. Genet uses Rust and `egui` and connects directly to Docker over a Unix socket.

![Genet showing a searchable container list, live logs, and resource usage for a running container](assets/screenshots/genet-overview.png)

*Preview with sample containers, logs, and statistics.*

## Install

Genet needs a Linux or macOS desktop, a running Docker Engine, and access to its Unix socket.

### Recommended: install from source with install.sh

Install a recent stable Rust toolchain with Cargo. On macOS, install the Xcode Command Line Tools as well. Clone the repository, then run the installer:

```sh
git clone https://github.com/partg952/Genet-Docker-Client.git
cd Genet-Docker-Client
./install.sh
```

The installer builds the release binary and sets Genet up for your account.

- **Linux** — Search for **Genet** in your application menu. The installer registers a `.desktop` entry and installs the icon and executable under `$XDG_DATA_HOME` or `~/.local/share`.
- **macOS** — Open **Genet.app** in your user Applications folder (`~/Applications`) in Finder. The installer builds and signs the app locally.

Run `./install.sh` again from the checkout after updating the source.

### Prebuilt archives (no Rust required)

If you don't have a Rust toolchain, use a prebuilt archive from the [v0.1.0 release](https://github.com/partg952/Genet-Docker-Client/releases/tag/v0.1.0). It carries an archive per platform: `genet-v0.1.0-linux-x86_64.tar.gz` for Linux x86-64, and `genet-v0.1.0-macos-arm64.tar.gz` or `genet-v0.1.0-macos-x86_64.tar.gz` for macOS on Apple silicon or Intel. The archives contain standalone executables.

One line installs the right archive for your machine, unpacks it into `~/.local/bin` and starts it.

Linux x86-64:

```sh
mkdir -p ~/.local/bin && curl -L https://github.com/partg952/Genet-Docker-Client/releases/download/v0.1.0/genet-v0.1.0-linux-x86_64.tar.gz | tar -xz -C ~/.local/bin && ~/.local/bin/genet
```

macOS, Apple silicon or Intel. `uname -m` prints `arm64` on Apple silicon and `x86_64` on Intel, which are the two macOS archive names, so one line covers both:

```sh
mkdir -p ~/.local/bin && curl -L https://github.com/partg952/Genet-Docker-Client/releases/download/v0.1.0/genet-v0.1.0-macos-$(uname -m).tar.gz | tar -xz -C ~/.local/bin && ~/.local/bin/genet
```

curl does not set the quarantine flag, so Gatekeeper does not stop it. A download through a browser would: the archives are not notarised, so that route needs right-click then **Open**.

## Running from source

Run `cargo run --locked` from the checkout to launch a development build.

Genet checks for a Unix socket in this order.

1. The path in `DOCKER_HOST` when it starts with `unix://`.
2. `~/.docker/run/docker.sock` if it exists. Docker Desktop uses this path on macOS.
3. `/var/run/docker.sock`.

If Genet can’t load containers, check that Docker is running and your account can access the socket. Click **Refresh** after restoring access.

Run the tests with `cargo test --locked`. They use sample responses and run without a Docker daemon.

## Using Genet

- **Containers** groups containers by state. Search by name, image, or ID prefix. Docker events update the list when containers start or stop.
- **Panels** collapse independently. Click **«** beside search or **»** beside Container details. Click the reverse arrow to reopen a panel. The collapsed list shows short names and status dots. Hover for the full name or click to switch containers.
- **Logs** shows stdout and stderr. **Wrap** is on by default. Turn it off to scroll horizontally. Scroll up to pause automatic scrolling, then turn on **Follow** to jump back to the newest line. **Copy logs** copies the lines in memory.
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
