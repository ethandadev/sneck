# Installing Sneck

Works from the first release on. Each script needs no administrator, can be run twice without harm, and changes nothing until the new version is downloaded, checked and proven to start.

If an installation was interrupted, run the script again. It puts back what was moved, or finds out whether the new version works.

## Mac

Needs a Mac with Apple silicon and macOS 26.

**Once, before the first install:** you need a certificate to sign with. Skip this if you have a paid Apple developer account with a Developer ID, or already build your own apps.

1. Install Xcode from the App Store and open it once.
2. In Xcode choose Settings, then Accounts, and add your Apple account. A free one is enough.
3. Select the account, choose Manage Certificates, then + and Apple Development.

**Install or update.** Open Terminal and paste:

```
curl --disable --proto '=https' -fLO https://raw.githubusercontent.com/ethandadev/sneck/main/scripts/install/install-macos.sh
bash install-macos.sh
```

- If macOS asks to use your signing key, choose Always Allow.
- If the script says macOS did not let it replace Sneck, allow Terminal in System Settings, Privacy & Security, App Management, then run it again.

**Go back to the version before:** `bash install-macos.sh --back`. The same command returns to the newer one.

Sneck is in `Applications` inside your home folder. The previous version is in the hidden folder `.sneck` next to it.

### With a Developer ID

The script then also has Apple notarize each version. Save your sign-in for that once. It stays in your keychain:

```
xcrun notarytool store-credentials sneck-notary
```

### What an update keeps

macOS remembers permissions and keychain access by who signed an app, not by its file. The script always signs with the certificate that signed the installed copy.

| | Same certificate as before | Another certificate, or a move from free to Developer ID |
|---|---|---|
| Permissions such as Accessibility and Automation | Kept | Asked again, once |
| Sneck's key in the keychain | Kept with a Developer ID. With a free certificate macOS may ask for your login password after each update | Asked once |
| Your data and settings | Kept | Kept |

- The free certificate ends after a year. If Xcode makes a new one under the same name, macOS takes it for the same signer.
- The script stops and explains before it uses another certificate. You then decide with `--identity`.
- The keychain line for a free certificate is read from Apple's published source, not yet seen on a Mac. The first update visit checks it.

## Windows

Needs Windows 11 24H2 or later on an x64 PC. Open Terminal normally, not as administrator, and paste:

```
curl.exe --disable --proto "=https" -fLO https://raw.githubusercontent.com/ethandadev/sneck/main/scripts/install/install-windows.ps1
powershell -ExecutionPolicy Bypass -File install-windows.ps1
```

Run the second line again to update. Add `-Back` to go back to the version before, and again to return.

Sneck is in `%LOCALAPPDATA%\Programs\Sneck`, with a shortcut in the Start menu.

### Smart App Control

Sneck is not signed for Windows. Smart App Control decides what that means:

| State | What happens |
|---|---|
| Off | Sneck runs |
| Evaluation | Sneck runs. Windows may turn it on later by itself, and Sneck then stops opening |
| On | Windows blocks Sneck. There is no exception for a single program |

See it in Windows Security, App & browser control, Smart App Control settings. The install script only reads it and never changes it. If it is on, you choose between turning it off, which lowers the protection for every program, and paying for signing, see below.

### Your choice: reading text in pictures on Windows (action 68)

Microsoft supports its built-in text recognition only for apps with a package identity. An identity without a full installer package needs a certificate that the PC trusts, so the script does not set one up. On Windows, action 68 waits for your decision:

| Option | Cost | What it means |
|---|---|---|
| Try the built-in recognition without an identity | Free | Not supported by Microsoft. It may work today and stop later. One check on your PC shows it |
| Your own certificate, trusted only for your Windows account | Free | No administrator. Your account then trusts everything signed with that key, so the key must be kept safe. Does not satisfy Smart App Control |
| Text recognition shipped inside Sneck | Free, a larger download | No identity needed. The free models we found read only Latin letters |
| Azure Artifact Signing | About 10 US dollars a month | A trusted signature, which also solves Smart App Control. For individuals only in the USA and Canada |
| A certificate from another seller | About 150 to 300 US dollars a year | The same, without that limit on countries |

We suggest the first check, and the third option if it fails.

## Checking who built a download

The scripts make these checks before anything from a download runs, and stop if one fails. There is no option to skip them.

| Check | What it proves | What it does not prove |
|---|---|---|
| The checksum | The file is complete, and is the one that the next check is about | Who built it. The checksum is stored next to the file, so whoever replaces one can replace the other |
| GitHub's records. The script asks GitHub's public interface who built a file with exactly this SHA-256 | GitHub says that the release workflow of this repository built this file, started on the main branch or by the tag of this version. This stops a release whose files were replaced afterward | That the record is genuine. The script trusts GitHub's answer and does not check the signature in the record. GitHub does not document whether it checks one that is uploaded, so someone who can write to the repository might get a false one in |
| GitHub's `gh` tool, if it is installed. It needs no sign-in | The signature in the record is genuine, so a run of this workflow made it | That the code is good. It proves which workflow built the file, not what the code does |

Nothing here protects you from someone who controls the whole GitHub account, or who can write to the repository. That person can change the code on the main branch, or push a tag such as `v9.9.9` that points at changed code, and let the real workflow build it. The scripts accept both. Whoever can change the main branch can also change the install script, which you download from there and which nothing checks. So keep the account safe with two-factor sign-in, and give write access to nobody you would not let install programs on your computer. `docs/building.md` lists who can publish, and has an optional rule for tags.

GitHub answers 60 such questions an hour for each internet address, and each run asks one or two. If GitHub cannot be reached, or that limit is used up, the script stops, changes nothing, and says what to do.

## Removing Sneck

Quit Sneck first. This leaves your data:

- **Mac:** delete `Sneck.app` and the hidden `.sneck` folder from `Applications` in your home folder.
- **Windows:** delete `%LOCALAPPDATA%\Programs\Sneck` and the Start menu shortcut.

Sneck keeps your data in `~/Library/Application Support/sneck.launcher` on a Mac, and in `%APPDATA%\sneck.launcher` and `%LOCALAPPDATA%\sneck.launcher` on Windows. Delete those folders only if you want to lose it.
