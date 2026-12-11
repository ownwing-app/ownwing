# OwnWing Drive

Your OwnWing Files drive in Finder (Mac) or File Explorer (Windows), as "OwnWing" beside iCloud
Drive or OneDrive, with OwnWing's mark in the menu bar or beside the clock. Sign in with OwnWing in
your browser; OwnWing Drive reaches Files as the iPhone does, and files download when you open them.
How to use it: [docs/computers.md](../../docs/computers.md). Why it exists and what it doesn't do:
decision 0022 (`tools/agent/decisions/0022-ownwing-drive.md`).

- `mac/`: an Xcode project (`project.yml`, XcodeGen), macOS 14 or later: the menu-bar app and the
  iPhone's File Provider (`clients/ios/FileProvider`) as its Finder extension. On a Mac with Xcode
  signed in to your Apple team and `brew install xcodegen`: `scripts/mac.sh install` builds
  `mac/.build/app/OwnWing Drive.app`, signs it with your team (your bundle prefix and team id:
  `mac/Base.xcconfig`) and opens it; `test` runs DriveCore's tests, `zip` makes a release's zip.
- `windows/`: Rust on Win32 and the Cloud Files API, Windows 10 or 11, cross-compiled on Linux:
  `scripts/windows.sh` ([windows/README.md](windows/README.md)).

Where to change what: `tools/agent/trees/drive.md`.
