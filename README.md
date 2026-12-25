# VI OpenWorld Radio (beta)

Convert in-game radio stations to your unique Spotify playlists. 

**Built on [GTA-VI-Spotify-Radio](https://github.com/c4k3ss/GTA-VI-Spotify-Radio) by c4k3ss.** See [CREDITS.md](CREDITS.md).

**This project is largely AI-generated.** See [AI_DISCLOSURE.md](AI_DISCLOSURE.md).

![The Customize tab of the setup app](docs/customize.png)

**Download:** [https://github.com/UnimpressivelyRural/VI-OpenWorld-Radio/releases](https://github.com/UnimpressivelyRural/VI-OpenWorld-Radio/releases)

## Features

* Put a playlist on any station. Other stations keep the game's own audio.
* Music plays through the game's audio, so it sounds like it is coming from the radio.
* Song title and artists on the radio wheel.
* Stations behave like live radio: time passes while you are away.
* Your own station names and square logos.
* A setup app, so you never have to edit a file by hand.

## Before you start

You need all of these:

| What | Notes |
|---|---|
| Windows 11 | Windows 10 is untested. |
| The game already running on your PC, **build 1.0.2.1** | This project does not include the game or a way to run it, and cannot help you get either. Use a copy you own. |
| [VISE](https://github.com/letilav0/VISE) installed in that game | The mod loader. |
| Spotify **desktop app**, signed in | The web player does not work. |
| Spotify **Premium** | Needed for the developer app below and for playback control. |
| Playlists that are **yours** (or that you collaborate on) | Spotify does not let the app read other people's playlists. To use one, copy its songs into a playlist of your own. |

This is for single-player, offline play.

## Step 1: Install VISE

1. Open the [latest VISE release](https://github.com/letilav0/VISE/releases/latest) and follow the instructions on the
   [VISE page](https://github.com/letilav0/VISE#readme).
2. Start the game once, then close it. You should have a `plugins` folder and a `vise.log` file next to the program
   that runs the game.

## Step 2: Download VI OpenWorld Radio

1. Go to **Releases** on this page and download `VI-OpenWorld-Radio-<version>.zip`.
2. Optional but recommended: [check the download](SECURITY.md).
3. Right-click the zip, choose **Extract All**.
4. Copy `ow_radio.asi` and `ow_radio_setup.exe` into the `plugins` folder from Step 1.

If you used beta 1 or 2, delete `vi_radio_allstations.asi` and `vi_radio_setup.exe` from `plugins`, so that only one
copy of the mod is loaded. Your settings carry over.

Windows may say it protected your PC, because the app is not code-signed. If you have checked the download and trust
it, choose **More info > Run anyway**.

## Step 3: Create your free Spotify developer app

This gives the mod permission to use **your** account. You do it once. You are not writing any code.

1. Go to <https://developer.spotify.com/dashboard> and log in with your normal Spotify account. Accept the terms.
2. Click **Create app**.
3. Fill in:
   * **App name:** anything, for example `My game radio` (Spotify does not allow "Spotify" in the name)
   * **App description:** anything
   * **Redirect URIs:** `http://127.0.0.1:8888/callback` (exactly this), then press **Add**
   * **Which API/SDKs are you planning to use?** tick **Web API**
4. Tick the agreement box and press **Save**.
5. Open the app's **Settings** and copy the **Client ID**.

You do **not** need the Client Secret. Never give the secret or your password to anyone.

Spotify changes this website from time to time, so a button may be named slightly differently. Spotify's developer
terms also limit how its audio may be used. Read them; this project has not been reviewed by Spotify.

## Step 4: Set up your stations

1. Open the Spotify desktop app. Go to **Settings > Playback**, turn **Normalize volume** on and set the volume
   level to **Normal**. **This is required for even volume:** without it, some songs play much louder than others.
2. Run `ow_radio_setup.exe` from the `plugins` folder.
3. **Account** tab: check that **Mod folder** is your `plugins` folder. Paste your Client ID and press
   **Sign in with Spotify**. Approve in the browser.
4. **Stations** tab: your playlists are listed on the right. Click one to copy its link, then paste it into a
   station's box (Ctrl+V). You can also copy a link from Spotify (right-click a playlist > **Share** >
   **Copy link to playlist**), paste it, then press **Check links**.
5. **Customize** tab (optional): rename stations (up to 32 characters) or add logos. Logos must be square.
6. Press **Apply**.

## Step 5: Play

Start Spotify, then the game. Get in a car and pick one of your stations. Close the game before changing settings.

## Updating

* **This mod:** download the new release and replace the two files. Your settings stay.
* **VISE:** the setup app's **Account** tab shows your version and the newest one, with a download link.

The mod does not use any VISE programming interface; VISE only loads it. That makes VISE updates unlikely to break it,
but a new VISE version cannot be tested before it exists. If something breaks after an update, go back to the previous
VISE release and open an issue. A different **game** build will not work: the mod detects it and leaves the game alone.

## Troubleshooting

| Problem | Try |
|---|---|
| Stations play the game's songs | Check the `.asi` is in `plugins`, that you pressed Apply, and that `ow_radio.log` appeared there. |
| Sign-in fails | The Redirect URI must match exactly. Close anything else using port 8888. |
| A playlist shows an error | It must be your own or a collaborative playlist. |
| No sound | Open the Spotify desktop app and play any song once. Allow audio recording if your antivirus asks. |
| Music is very loud or very quiet from song to song | In Spotify, **Settings > Playback**: turn **Normalize volume** on, volume level **Normal**. |
| Spotify stays quiet after a crash | Raise Spotify in the Windows volume mixer, or start the game once more. |
| Crash after adding a name or logo | Press **Reset** on that station, then **Apply**. |

**Reporting a bug:** open an issue with `ow_radio.log`, your VISE version, and what you did. Look through the log first,
and **never attach `ow_radio_spotify_token.txt`**.

## Uninstall

Delete `ow_radio.asi`, `ow_radio_setup.exe`, the `ow_radio*` files and `ow_radio_logos` from `plugins`.
Remove the app's access at <https://www.spotify.com/account/apps/>.

## Building it yourself

With [rustup](https://rustup.rs), Python, and `pip install ziglang==0.17.1 cargo-zigbuild==0.25.1`:

    cd asi && cargo zigbuild --release --target x86_64-pc-windows-gnu
    cd ../gui && cargo zigbuild --release --target x86_64-pc-windows-gnu

The mod is `asi/target/x86_64-pc-windows-gnu/release/ow_radio.dll`; rename it to `ow_radio.asi`.

## Legal

[MIT license](LICENSE). Not affiliated with or endorsed by Rockstar Games, Take-Two Interactive, Spotify, VISE or
c4k3ss. Contains no game files or game code. Game, station and product names belong to their owners.
