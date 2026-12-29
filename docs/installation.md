# Installation

[Overview](../README.md) · [User guide](usage.md)

## Getting a build

Open [GitHub Releases](https://github.com/sercxanto/rs-timelog/releases) and download the file
for your system under **Assets**. Release downloads are available without signing in.

For a development build, sign in to GitHub, open a successful run on the
[Actions page](https://github.com/sercxanto/rs-timelog/actions/workflows/ci.yml), and download
the artifact for your system. Unzip the artifact to get the package files.

## Packages

`<version>` stands for the version number.

| System                          | Actions artifact            | File                                     | Kind                      |
| ------------------------------- | --------------------------- | ---------------------------------------- | ------------------------- |
| Windows (x64)                   | `rs-timelog-windows-latest` | `rs-timelog_<version>_x64-setup.exe`     | installer                 |
| Windows (x64)                   | `rs-timelog-windows-latest` | `rs-timelog_<version>_x64-portable.exe`  | runs without installation |
| macOS (Apple Silicon and Intel) | `rs-timelog-macos-latest`   | `rs-timelog_<version>_universal.dmg`     | disk image                |
| macOS (Apple Silicon and Intel) | `rs-timelog-macos-latest`   | `rs-timelog_<version>_universal.app.zip` | zipped app                |
| Linux (x86_64)                  | `rs-timelog-ubuntu-22.04`   | `rs-timelog_<version>_amd64.deb`         | package (Debian, Ubuntu)  |
| Linux (x86_64)                  | `rs-timelog-ubuntu-22.04`   | `rs-timelog_<version>_amd64.AppImage`    | runs without installation |

The packages are not signed with a publisher certificate, so Windows and macOS warn about them.
The [command line tool](cli.md) is not among these files.

## Windows

Run the installer, or start the portable `.exe` from any folder.

If SmartScreen stops it ("Windows protected your PC"), choose **More info**, then **Run anyway**.

rs-timelog needs the Microsoft Edge WebView2 runtime. Windows 11 and current Windows 10 include
it. The installer downloads it if it is missing. To use the portable `.exe` on a system without
it, install Microsoft's WebView2 Runtime first. Both versions use the same [settings](settings.md#settings).

## macOS

Open the disk image and drag rs-timelog to Applications, or unzip the `.app.zip` and move the app
where you want it.

The app is not signed with an Apple certificate and not notarized; it only carries an ad-hoc
signature.

- From macOS 15 on, open it once, close the warning, then go to **System Settings →
  Privacy & Security** and choose **Open Anyway**.
- On older versions, Control-click the app, choose **Open**, then confirm with **Open**.

macOS may instead call the downloaded app damaged. In that case remove the quarantine mark that
downloads get, in a terminal (adjust the path if the app is not in Applications), then open the app
again:

```sh
xattr -dr com.apple.quarantine /Applications/rs-timelog.app
```

This switches the check off for the app, so do it only for a download from this project's GitHub
pages.

## Linux

The CI builds these files on Ubuntu 22.04, so they are meant for that release or newer
distributions.

- **`.deb` (recommended):** install it with your software installer, or in the folder of the file
  with `apt`:

  ```sh
  sudo apt install ./rs-timelog_<version>_amd64.deb
  ```

  APT installs GTK 3, WebKitGTK 4.1, Ayatana AppIndicator and `xdg-utils` as needed.
  If APT cannot find WebKitGTK 4.1 on Ubuntu 22.04, check that the `jammy-updates` source includes
  `universe` and run `sudo apt update`. If APT reports that the system already has unmet dependencies
  and asks you to run `apt --fix-broken install`, run `sudo apt --fix-broken install` and review the
  proposed changes before accepting. Then retry the local package install. The app appears in the
  application menu after installation and can be pinned to the dock.

- **AppImage:** make the file executable and start it:

  ```sh
  chmod +x rs-timelog_<version>_amd64.AppImage
  ./rs-timelog_<version>_amd64.AppImage
  ```

  For a GNOME dock favorite that can start the app after it exits, open the AppImage in
  [Gear Lever](https://github.com/mijorus/gearlever) and integrate it. This registers an application
  menu entry that points to the AppImage's saved location. If you previously pinned a window
  started from the raw AppImage, remove that favorite. In the GNOME Activities overview, find the
  integrated entry, launch it, and add that entry to Favorites. Keep the integrated file at the
  location managed by Gear Lever. Both Linux packages use the same name and window class, so use
  one of the packaged versions for dock integration to avoid ambiguous window grouping. See also
  the [Linux limitations](#linux-limitations).

Both packages disable WebKit's accelerated compositing by default to avoid a blank window on
some Linux desktops. To test accelerated compositing on your desktop, launch the executable or
AppImage with `WEBKIT_DISABLE_COMPOSITING_MODE=0` in its environment.

## Linux limitations

- **AppImage.** Your editor and the first-start `gsettings` command inherit the AppImage's library
  settings. The Ubuntu Xfce/X11 package test passed with Mousepad and the distribution's gtimelog
  schema. Library conflicts can still affect other desktop setups. The `.deb` uses the system
  libraries.
