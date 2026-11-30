# Windows releases and in-app updates

Anya publishes a Windows x64 MSI and two separately downloaded components, Office and Deno. Maintainers build, sign and publish releases manually. Users can check progress and read release notes in **Settings → About** or the workbench sidebar.

## Build a signed release

Set the same version in `package.json`, `src-tauri/tauri.conf.json` and the `peek` package entries in `src-tauri/Cargo.toml` and `src-tauri/Cargo.lock`. Build on Windows x64 with the existing private key that matches `plugins.updater.pubkey` in the Tauri config. The build wrapper recognizes `%USERPROFILE%\.tauri\anya.key` and `aaai.key`. To use another location, set `TAURI_SIGNING_PRIVATE_KEY` to the key contents in your environment. Supply `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` for a password-protected key. Keep the private key out of source control. [Tauri updater signing](https://v2.tauri.app/plugin/updater/#signing-updates)

From the repository root, build and stage the release. For version 0.3.2, run

```powershell
pnpm tauri:build
pnpm release:json --tag v0.3.2 --notes "Smaller desktop updates and on-demand Office and Deno components."
```

The MSI and its Tauri signature are built in `src-tauri/target/release/bundle/msi/`. The release script generates `release/latest.json`, embeds the contents of the MSI signature in it and stages the upload set in `release/v0.3.2/`.

| Files to publish                                                 | Purpose                                                     |
| ---------------------------------------------------------------- | ----------------------------------------------------------- |
| `Anya_0.3.2_x64.msi` and `.msi.sig`                              | Full installer for new installs, older clients and recovery |
| `Anya-office-win32-x64-<hash>.zip`                               | Office libraries, renderer and private Node runtime         |
| `Anya-deno-win32-x64-<hash>.zip`                                 | Deno runtime                                                |
| `latest.json`                                                    | Version, release notes, MSI URL and signature               |
| `Anya_<from>_to_<to>_x64.delta` and `.delta.sig`, when generated | Smaller transfer for clients with the matching baseline     |

### Delta updates

Clients on 0.3.1 and earlier use the complete 0.3.2 installer. Version 0.3.2 is the first baseline for future delta updates. Retain the exact published MSI and its signature alongside future release builds. For subsequent stable releases the script selects the highest earlier signed installer available locally from version 0.3.2 onward. To select the exact published baseline explicitly, add `--previous-msi <path-to-published-msi>` to `pnpm release:json`.

The generator omits the optional delta if it saves less than 10% or exceeds its five-minute generation limit. A client verifies the patch signature and base hash, reconstructs the installer, and checks the resulting MSI signature before installation. A missing baseline, an inapplicable patch or a verification failure sends the client to the full MSI. Both download paths can resume after a restart when the server supports HTTP byte ranges.

## Publish to both release hosts

1. Upload **all files** from the staging directory to the matching version tag on GitCode and GitHub, preserving the filenames. Include both component ZIPs on every version tag even when their contents match an earlier release. Clients that need a component fetch it from their installed app version’s tag. [GitCode releases](https://gitcode.com/GuoLvaita/Anya/releases) · [GitHub releases](https://github.com/rururunu/Anya/releases)
2. Once the versioned assets are available, publish the GitHub release as the latest stable release and put the same `latest.json` on the GitCode `latest` release. Clients check GitCode first and fall back to GitHub on a request error. [GitCode update manifest](https://gitcode.com/GuoLvaita/Anya/releases/download/latest/latest.json) · [GitHub update manifest](https://github.com/rururunu/Anya/releases/latest/download/latest.json)
3. Confirm both manifests report the intended version. Verify the versioned MSI and component downloads on both hosts. From the previous app version, open **Settings → About** to check for and apply the update. On a fresh install, open **Settings → Components → Download now** to exercise the Office and Deno downloads.

[Office workflows](./office.md) · [简体中文](./release.zh-CN.md)
