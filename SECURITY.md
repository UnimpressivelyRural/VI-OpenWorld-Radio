# Is this safe?

No one can promise that any program is safe. This is what you can check for yourself.

## 1. The downloads are built by GitHub from the public source

The files on the Releases page are made by [the release workflow](.github/workflows/release.yml), on GitHub's own
machines, from the source in this repository. Nobody's personal PC is involved. Each release run is public under the
**Actions** tab.

## 2. Check the hash

A SHA-256 hash is a fingerprint of a file. Change one byte and the fingerprint changes. Each release has a
`SHA256SUMS.txt`. In PowerShell, in your download folder:

    Get-FileHash .\VI-OpenWorld-Radio-*.zip -Algorithm SHA256

Compare the result with the line for that file in `SHA256SUMS.txt` (capital or small letters do not matter). A match
means you have the file that was published. It does **not** say the file is harmless.

## 3. Check the attestation (stronger)

GitHub signs a record that a file was built by this repository's workflow. With the
[GitHub CLI](https://cli.github.com/) installed:

    gh attestation verify <downloaded file> --repo OWNER/VI-OpenWorld-Radio

Replace `OWNER` with the account name in this page's address.

## 4. Scan it

Upload the files to [VirusTotal](https://www.virustotal.com). Some antivirus programs may flag a game mod because it
changes a running game's memory and records another app's audio. A flag is worth taking seriously: open an issue.

## What the programs do on your PC

The mod (`.asi`), while the game runs:

* changes the running game's memory: station audio, station names and icons, song text, the dancing. No game file is changed.
* records **Spotify's** audio only (not your microphone or other apps) so it can play through the game's radio
* turns Spotify down in the Windows volume mixer, and restores it afterwards
* plays, pauses and skips Spotify, and reads the song shown in Spotify's window
* reads your controller, for skipping songs
* reads Spotify's settings and local file list, to match loudness
* connects to `accounts.spotify.com` and `api.spotify.com`
* writes its settings, log and state files (`ow_radio*`) next to itself

The setup app writes the settings and logo files, opens your browser to sign in (listening briefly on
`127.0.0.1:8888`), connects to Spotify, writes a short log (`ow_radio_setup.log`), downloads your playlists' cover pictures from Spotify's picture servers
(`*.scdn.co`, `*.spotifycdn.com`), and asks `api.github.com` for the newest VISE version number.

Neither program updates itself, collects analytics, or sends anything to the authors.

**Your sign-in** is stored as plain text in `ow_radio_spotify_token.txt`. Never share that file.

## Reporting a problem

Open an issue. If it is a serious security hole, use **Security > Report a vulnerability** instead.
