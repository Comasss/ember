# Testing the installer in a VM

The installer's round trips run in CI against a fake platform in a temporary folder
(`crates/installer/src/ops.rs`). This is the test on a real system, with a real Discord Phoenix.
Run it only in a throwaway machine: Windows Sandbox, or a VM with a snapshot taken before Ember
is installed. Never on a computer you use.

Each run proves three things:

1. Install, start and uninstall leave the system as they found it, Discord's own files included.
2. When Discord's setup or updater rewrites its shortcuts, Ember routes them again, and
   uninstalling points them back at Discord.
3. The command line's exit codes match the README.

Nothing here signs in to Discord: the checks need a Discord install, not an account. If you sign
in to see Ember's settings, use an account with Phoenix access and change nothing.

## The release to test

While the repository is private, its releases need a GitHub sign-in, which the installer does not
have. So the VM gets the release's files and serves them itself, at `EMBER_SITE` (plain http is
allowed on `localhost` only).

On your own computer, download the release you want to test into an empty folder:

```sh
gh release download prerelease -R Comasss/ember -D ember-test/site/download/prerelease
```

`prerelease` is the rolling release a push to the `prerelease` branch publishes. Every asset goes
in, `SHA256SUMS` included, since the installer checks each file against it. Also copy the Discord
Phoenix installer (Windows) or build (Linux) you have access to into `ember-test`.

## Windows (Windows Sandbox)

Windows Sandbox comes with Windows 11 Pro (Turn Windows features on or off, Windows Sandbox). It
starts clean every time and keeps nothing when closed, so it is its own snapshot. A Hyper-V or
VirtualBox VM with a checkpoint works the same way.

Save this as `ember-test.wsb` next to the `ember-test` folder, fix `HostFolder`, and open it:

```xml
<Configuration>
  <Networking>Enable</Networking>
  <MappedFolders>
    <MappedFolder>
      <HostFolder>C:\Users\you\ember-test</HostFolder>
      <SandboxFolder>C:\ember-test</SandboxFolder>
      <ReadOnly>true</ReadOnly>
    </MappedFolder>
  </MappedFolders>
</Configuration>
```

In the Sandbox, install Discord Phoenix from `C:\ember-test` and quit it. Then open PowerShell.

### The local release server

Keep it running in its own PowerShell window for the whole test:

```powershell
$root = 'C:\ember-test\site'
$http = [System.Net.HttpListener]::new()
$http.Prefixes.Add('http://localhost:8000/')
$http.Start()
while ($http.IsListening) {
   $ctx = $http.GetContext()
   $path = Join-Path $root ($ctx.Request.Url.AbsolutePath.TrimStart('/') -replace '^latest/download/', 'download/prerelease/')
   if (Test-Path -PathType Leaf $path) {
      $bytes = [IO.File]::ReadAllBytes($path)
      $ctx.Response.OutputStream.Write($bytes, 0, $bytes.Length)
   } else {
      $ctx.Response.StatusCode = 404
   }
   $ctx.Response.Close()
}
```

`latest/download` (stable) is served from the same files, so both channels work. In every other
window, and for Ember started from a shortcut, point Ember at it:

```powershell
[Environment]::SetEnvironmentVariable('EMBER_SITE', 'http://localhost:8000', 'User')
$env:EMBER_SITE = 'http://localhost:8000'
```

### The state to compare

Save this as `C:\state.ps1`. It records every shortcut's target and arguments in the Start Menu,
on the Desktop and pinned to the taskbar; Ember's registry entries; and a hash of every file
under Ember's folder and Discord's.

```powershell
param([string]$Out)
$shell = New-Object -ComObject WScript.Shell
$dirs = @(
   [Environment]::GetFolderPath('Programs'),
   [Environment]::GetFolderPath('Desktop'),
   "$env:APPDATA\Microsoft\Internet Explorer\Quick Launch\User Pinned\TaskBar"
)
$lines = foreach ($dir in $dirs) {
   Get-ChildItem -Recurse -Filter *.lnk $dir -ErrorAction SilentlyContinue | ForEach-Object {
      $lnk = $shell.CreateShortcut($_.FullName)
      "lnk  $($_.FullName) -> $($lnk.TargetPath) $($lnk.Arguments) | icon $($lnk.IconLocation)"
   }
}
$lines += Get-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run' -ErrorAction SilentlyContinue |
   Out-String -Stream | Where-Object { $_ -match '\S' -and $_ -notmatch '^PS' } | ForEach-Object { "run  $_" }
$lines += if (Test-Path 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Ember') { 'key  Uninstall\Ember' }
foreach ($dir in "$env:LOCALAPPDATA\Ember", "$env:LOCALAPPDATA\DiscordPhoenix") {
   $lines += Get-ChildItem -Recurse -File $dir -ErrorAction SilentlyContinue |
      Get-FileHash | ForEach-Object { "file $($_.Path) $($_.Hash)" }
}
$lines | Sort-Object | Set-Content $Out
```

`Compare-Object (Get-Content A) (Get-Content B)` then shows what changed between two states.

### Pass 1: install and uninstall, with Discord never started

```powershell
C:\state.ps1 C:\before.txt
C:\ember-test\site\download\prerelease\ember-installer-windows-x86_64.exe --install --channel prerelease --yes; $LASTEXITCODE
C:\state.ps1 C:\installed.txt
Compare-Object (Get-Content C:\before.txt) (Get-Content C:\installed.txt)
```

Expect exit 0, and only these differences: the `Ember.lnk` shortcuts in the Start Menu and on
the Desktop; Discord's own shortcuts now pointing at `%LOCALAPPDATA%\Ember\ember.exe`; the
`Uninstall\Ember` key; files under `%LOCALAPPDATA%\Ember`. Nothing under
`%LOCALAPPDATA%\DiscordPhoenix` may change. Ember also shows in Settings, Apps, Installed apps.

```powershell
& "$env:LOCALAPPDATA\Ember\ember-installer.exe" --uninstall --yes; $LASTEXITCODE
C:\state.ps1 C:\after.txt
Compare-Object (Get-Content C:\before.txt) (Get-Content C:\after.txt)
```

Expect exit 0 and no differences at all. Run the uninstall a second time: it exits 5 (not
installed).

### Pass 2: start Discord, and let its setup rewrite the shortcuts

Close the Sandbox and open it again for a clean start (or restore the VM's checkpoint), then
repeat the setup above and `C:\state.ps1 C:\before.txt`.

1. Install with the window instead: run `ember-installer-windows-x86_64.exe` with no arguments,
   pick the Discord it found, the prerelease channel, and Install.
2. Start Discord from the Start Menu's `Ember` shortcut. Ember's settings page must be there,
   and the plugins must load. Quit Discord.
3. Rewrite the shortcuts the way Discord does: run the Discord Phoenix installer again over the
   existing install. If it is the same version and does nothing, delete Discord's Start Menu
   shortcut and create it again pointing at Discord's exe, which is what its setup writes.
   `C:\state.ps1 C:\rewritten.txt` must show Discord's shortcut pointing at Discord, not Ember.
4. Start Discord from that rewritten Discord shortcut. This one start is without Ember. Quit.
5. Start it from the `Ember` shortcut once, and quit. Ember routes the shortcuts on every start,
   so `C:\state.ps1` must now show Discord's shortcut pointing at `ember.exe` again, with an icon
   file that exists.
6. If Discord offers an update, take it, then repeat step 5: after an update that renames
   Discord's exe, the shortcuts' icons must point at the new exe.
7. `--repair --yes` exits 0 and changes nothing visible.
8. Uninstall from Settings, Apps, Installed apps, Ember, Uninstall. This runs the installer
   with `--uninstall`, which asks in a console window: answer `y`. Then compare with
   `C:\before.txt`.

Expect no differences other than inside `%LOCALAPPDATA%\DiscordPhoenix`, where Discord itself
writes its data and updates. Discord's shortcuts must point at Discord's current exe. If Discord
updated in step 6, that exe is the new one, which is the right target, not a leftover. Search
for anything Ember wrote into Discord's folder, which must find nothing:

```powershell
Get-ChildItem -Recurse "$env:LOCALAPPDATA\DiscordPhoenix" -Include phoenix.dll, ember* -ErrorAction SilentlyContinue
```

## Linux (a VM with a snapshot)

Any desktop VM works, for example Ubuntu 24.04 or Fedora 41 in virt-manager, GNOME Boxes or
VirtualBox. Install Discord Phoenix for Linux in it from the build you have access to, put the
`ember-test` folder in the VM (a shared folder or `scp`), and take a snapshot named `clean`.

### The local release server

In its own terminal, for the whole test:

```sh
cd ~/ember-test/site && mkdir -p latest && ln -sfn ../download/prerelease latest/download
python3 -m http.server 8000 --bind 127.0.0.1
```

In the terminal you test from:

```sh
export EMBER_SITE=http://localhost:8000
installer=~/ember-test/site/download/prerelease/ember-installer-linux-x86_64
chmod +x "$installer"
```

### The state to compare

```sh
state() {
   find ~/.local ~/.config ~/Desktop /opt -xdev \( -type f -o -type l \) 2>/dev/null |
      grep -v -e '/\.cache/' -e '/discord-phoenix/' -e '/recently-used' |
      sort | while read -r f; do
         if [ -L "$f" ]; then echo "link $f -> $(readlink "$f")"; else sha256sum "$f"; fi
      done > "$1"
}
```

Add the folder Discord is installed in to the `find` if it is not under `/opt` or `~/.local`.

### Pass 1: install and uninstall, with Discord never started

Make one desktop entry of Discord's own first, so the test also proves that an entry Ember
replaces comes back byte for byte:

```sh
mkdir -p ~/.local/share/applications
printf '[Desktop Entry]\nType=Application\nName=Discord\nExec=/opt/discord-phoenix/bin/discord-phoenix\n' \
   > ~/.local/share/applications/com.discord.libdiscord.desktop
state ~/before.txt
"$installer" --install --channel prerelease --discord /path/to/discord --yes; echo "exit $?"
state ~/installed.txt; diff ~/before.txt ~/installed.txt
"$HOME/.local/share/ember/ember-installer" --uninstall --yes; echo "exit $?"
state ~/after.txt; diff ~/before.txt ~/after.txt && echo "same as before"
```

The installer keeps a copy of itself in `~/.local/share/ember`; if it is not there, run
`"$installer" --uninstall --yes` instead. Expect exit 0 from both. After install, the
differences are the launcher (`~/.local/bin/ember` and `~/.local/share/ember`), the two desktop
entries and the icon. After uninstall, `diff` must print nothing: the entry you made is back
byte for byte, and Discord's files never changed.

Also check the exit codes: `"$installer" --install --discord /nonexistent --yes` exits 3,
`"$installer" --repair --yes` before an install exits 5, and `"$installer" --bogus` exits 2.

### Pass 2: start Discord, and let its updater rewrite the desktop entry

Restore the `clean` snapshot, start the server again, and `state ~/before.txt`.

1. Install with the window: run `"$installer"` with no arguments.
2. Start Discord from the app menu's Ember entry. Ember's settings page must be there. Quit.
3. Rewrite the entry the way Discord's updater does: write Discord's own
   `com.discord.libdiscord.desktop` over Ember's, as in pass 1. The app menu's Discord entry now
   starts Discord without Ember.
4. `"$installer" --repair --yes` exits 0, reports that the entry changed since the install, and
   writes Ember's back. The app menu starts Discord with Ember again.
5. If Discord updates itself, start it once more from the Ember entry: Ember must still load.
6. Uninstall with `--uninstall --yes`, then `state ~/after.txt; diff ~/before.txt ~/after.txt`.

Expect no differences outside Discord's data folder (`~/.local/share/discord-phoenix`, left out
of `state`), and no `ember` folder inside it. With `--keep-data`, that `ember` folder is the one
thing left, and a later install picks its plugins and settings up again.

## Report

For each pass, keep the installer's output, the exit codes and the `Compare-Object` or `diff`
output. Any difference not listed as expected above is a bug: note what it was, then restore
the snapshot before the next run.
