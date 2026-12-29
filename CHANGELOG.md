# Changelog

Notable changes to Genet. Each version is tagged on `master`, and the archives for it are attached to its release.

## v0.1.1 — 29 December 2026

### Fixed

- Genet finds the Docker socket instead of assuming `/var/run/docker.sock`. It uses the path in `DOCKER_HOST` when that starts with `unix://`, then `~/.docker/run/docker.sock` when that file exists, then `/var/run/docker.sock`. The event stream uses the same path. On macOS this means Docker Desktop works without turning on **Settings → Advanced → Allow the default Docker socket to be used**.

### Added

- `install-release.sh`, one command that picks the archive for Linux x86-64, Apple silicon or Intel Mac, and installs the binary, the app icon and a launcher.
- A terminal launcher at `~/.local/bin/genet`. If a `genet` command is already there, it is moved aside and the backup path is printed.
- Desktop launchers and app icons for Linux and macOS.
- Collapsible panels, and logs with wrap (on by default), follow, copy and clear.

### Changed

- The Linux archive is built on Ubuntu 22.04, so it needs glibc 2.35 instead of 2.43. It runs on Ubuntu 22.04, Ubuntu 24.04 and anything newer; the v0.1.0 archive needed glibc 2.43 and would not start on either.
- Both platforms are built in CI: Linux inside an Ubuntu 22.04 container, macOS on arm64 and x86_64 runners. The Linux job fails if the binary starts asking for a newer glibc than 2.35.
- On a glibc older than 2.35, `install-release.sh` builds from source when Cargo and git are installed, and otherwise prints the two commands to run.

## v0.1.0 — 26 December 2026

First release.

- Containers grouped by state, with search by name, image or ID prefix.
- Start and stop containers; the list resyncs when the event stream reconnects.
- Logs with follow, wrap, copy and clear. Clearing the view leaves Docker's history intact.
- Details and live stats for the selected container: CPU, memory usage and limit, network traffic, disk I/O and PID count.
- Archives for Linux x86-64, Apple silicon and Intel Mac. The Linux archive was built on Fedora 44 and needs glibc 2.43.
