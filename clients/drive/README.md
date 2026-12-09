# OwnWing Drive

Your OwnWing Files drive in Finder (Mac) or File Explorer (Windows), with OwnWing's mark in the
menu bar or beside the clock. Sign in with OwnWing in your browser; OwnWing Drive makes its own app
password for Files and connects the drive over WebDAV. How to use it: [docs/computers.md](../../docs/computers.md).
Why it exists and what it doesn't do: decision 0022 (`tools/agent/decisions/0022-ownwing-drive.md`).

- `mac/`: a Swift package, macOS 14 or later. On a Mac with Xcode: `scripts/mac.sh` builds
  `mac/.build/app/OwnWing Drive.app` (`test`, `install`, `zip`).
- `windows/`: Rust on Win32, Windows 10 or 11, cross-compiled on Linux: `scripts/windows.sh`
  ([windows/README.md](windows/README.md)).

Where to change what: `tools/agent/trees/drive.md`.
