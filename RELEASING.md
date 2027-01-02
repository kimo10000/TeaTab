# Releasing one Windows installer

## Public v0.4.0 build

The authorized Milestone 7 merge builds an unsigned `0.4.0` browser and installer. The release job checks both versions, verifies the tested setup hash, publishes one EXE and checks the tag, asset digest and anonymous download. All earlier releases remain available. This build can check for updates. It requires manual installation, including the first upgrade to a signed release.

The following procedure covers a future release with a trusted publisher certificate. The isolated signing tests never supply release artifacts.

## Publisher build

Use a reviewed, stable numeric Cargo version on a clean Windows x64 signing machine. Install Rust MSVC, the Windows SDK, Visual Studio C++ Build Tools, Inno Setup 6 and PowerShell 7.2 or newer. Use a trusted Windows code signing certificate in the current user's Personal store. Its provider must expose the private key to SignTool. Keep hardware tokens, key material, passwords and access credentials outside the repository. The certificate thumbprint is a selector.

```powershell
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
$env:RUSTFLAGS = '-C target-feature=+crt-static'
cargo build --release --locked
pwsh -File .\scripts\Install.ps1 -SigningThumbprint $env:TEATAB_SIGNING_THUMBPRINT
```

Stop on any error. The script signs the staged application before packaging. Inno signs its uninstaller and the finished setup EXE. Production signing requires SHA-256 and a verified RFC 3161 timestamp. The build checks both the publisher and SignTool's Authenticode result. Inspect the installed app and uninstaller on a clean test system. Test an upgrade with the same signing certificate on both versions. If the certificate changes, distribute the first build under the replacement certificate through the manual installation path.

## Release review

1. Review the [Windows action map](TESTING.md) and [measurements](BENCHMARKS.md). Verify installation, saved profiles, rollback and uninstall. Keep unsigned test builds separate.
2. Check the stable tag and setup product version agree. Calculate the SHA-256 hash of the final signed `target\setup\TeaTab-Setup.exe`. Signing changes the hash.
3. After release approval, target the reviewed merge with a matching stable tag. Attach only `TeaTab-Setup.exe`. Include the final digest and upgrade instructions in the release notes.
4. Verify a fresh anonymous download against the signed installer hash. Check that the GitHub asset metadata contains that same digest. Exercise the update menu from the preceding signed version.

## Automated rehearsal

The [signed upgrade job](.github/workflows/signed-upgrade.yml) uses a separate hosted test machine and two short-lived, non-exportable test identities. It trusts their public certificates only on that disposable runner. A temporary copy of the old client reads local test metadata and installer bytes. Real Windows signature, version, size, digest and file-lock checks run unchanged. The replacement client uses production transport code. The job removes the test identities and exports no packages or keys.

This rehearsal cannot establish a trusted publisher identity, verify access to the publisher's key provider or test production timestamping. The public release workflow remains separate from development.
