# Credits

## GTA-VI-Spotify-Radio by c4k3ss

VI OpenWorld Radio is built on [GTA-VI-Spotify-Radio](https://github.com/c4k3ss/GTA-VI-Spotify-Radio) by
**c4k3ss**, MIT license, starting from its commit `8eb1f3b`. The hard part comes from that project: playing Spotify
through the game's own audio, the hooks into the game, the song text on the radio wheel, the capture of Spotify's sound,
controller skipping, loudness matching, and the station icon code.

Every source file in `asi/src` says at the top whether it comes from that project unchanged, was modified, or is new.

Changes made here: playlists on the game's own stations (instead of one extra station), Spotify sign-in and playlist
playback, stations that keep "playing" while you are away, custom station names and logos, the setup app, the VISE
version check, and the removal of the original's self-updater.

c4k3ss does not maintain or endorse this project. Please report problems here, not there.

## Others

* [VI-Patch](https://github.com/ZiZc3/VI-Patch) by ZiZc3: the wave player method, credited by the original project.
* [VISE](https://github.com/letilav0/VISE) by letilav0: the mod loader. Not included here.
* Rust libraries: see [THIRD_PARTY_LICENSES.txt](THIRD_PARTY_LICENSES.txt).
