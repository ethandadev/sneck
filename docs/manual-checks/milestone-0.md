# Milestone 0: one visit to both computers

About 12 minutes on the Mac and 8 on the PC. These are estimates, because nobody has done it yet. You install a small test app, follow what it says and paste two short results into the chat.

The test app is installed as Sneck, in the place and with the identity of the later app. That is the point: it shows whether permissions and updates will work.

## Before you start

- The two test builds must be published. The last section says how.
- On the Mac you need a certificate to sign with. [Installing Sneck](../install.md) explains it under "Once, before the first install". That takes longer than the visit, so do it on another day if you have none.
- Any text you have copied is put back after each test. Still, copy nothing you cannot copy again.
- Connect the screens you normally use. Screens with different scale settings are the interesting case.

## Mac

1. Open Terminal and paste:

   ```
   curl --disable --proto '=https' -fLO https://raw.githubusercontent.com/ethandadev/sneck/main/scripts/install/install-macos.sh
   bash install-macos.sh --version 0.0.1
   ```

   If macOS asks to use your signing key, choose Always Allow.
2. The app opens by itself. Go through the tests in order. Each one says first what it does and what it changes, and you can skip or repeat it.
3. In the test "Update", the app shows a line for Terminal. It installs the second build, which opens by itself and goes on where you were.
4. The last test locks the screen. Unlock it as usual.
5. On the last page choose Copy and paste the result into the chat. Then choose Clean up and close the app.

## Windows PC

1. Open Terminal normally, not as administrator, and paste:

   ```
   curl.exe --disable --proto "=https" -fLO https://raw.githubusercontent.com/ethandadev/sneck/main/scripts/install/install-windows.ps1
   powershell -ExecutionPolicy Bypass -File install-windows.ps1 -Version 0.0.1
   ```

2. The app opens by itself. Go through the tests in order.
3. On the last page, leave the app open and run the second line again with `0.0.2` at the end. The app closes and opens again by itself, and your results are still there.
4. Choose Copy and paste the result into the chat. It should begin with "Sneck visit, build 0.0.2". Then choose Clean up and close the app.

## Two things to know

- **Notification and sleep** is optional. It adds about 3 minutes on each computer. Skip it if you are short of time.
- **If you use a clipboard manager**, look at its history after the browser test. Text that starts with `sneck-` should not be there. If it is, say so in the chat. After the Electron test it may be there, and you can delete it.

## If something goes wrong

| What you see | What to do |
|---|---|
| A test ends with "not passed" | That is a result too. Go on, or repeat it if you moved the mouse or pressed a key |
| The test does not stop | Press the hotkey once. It stops before the next paste |
| Windows blocks the app, or the script says that Smart App Control is on | Stop there, change nothing, and write "Smart App Control is on" in the chat |
| The Mac script says that it may not replace Sneck | Allow Terminal in System Settings, Privacy & Security, App Management, then run the line again |
| The app closes or hangs | Open Sneck again. It goes on with what is left. If it does not open, send the file `sneck-visit.txt` from your home folder |
| What you had copied is gone | Say so in the chat. The result then holds "clipboard NOT PUT BACK" |

## What stays on the computer

Clean up removes the test key, the test notification and the saved state. These stay:

- The test app, until you install Sneck. On a Mac also its permissions, which Sneck needs too.
- The result file `sneck-visit.txt` and the install script, both in your home folder. You can delete them.

The result holds numbers, pass or fail and system versions. It has no window titles, names, paths or text of yours.

## For the people who build Sneck

**Publish the two builds:** in GitHub Actions, start "Release" on main with the option for the test app. It builds 0.0.1 and 0.0.2, checks both on macOS and Windows, and publishes them as prereleases. To publish them again after a fix, delete both releases together with their tags first.

**What GitHub's machines test as well**, with `sneck --check` after every relevant push (`native.yml`) and before publishing:

| Test | macOS | Windows |
|---|---|---|
| Node, esbuild and a native module start | Yes | Yes |
| What was copied comes back, and a newer copy stays | Yes | Yes |
| The hotkey can be registered, and the launcher window draws | Yes | Yes |
| The function that locks the screen exists | Yes, without calling it | Not needed |
| Clicks through the overlay | Only if the machine already allows Accessibility | Yes |
| Ten pastes into the browser and a terminal | Only if the machine already allows Accessibility | Yes |

The last two rows only report and never fail the build, because nobody has seen them run there yet.

**What only the visit can show:**

- Whether 50 pastes in a row reach the right window in your browser, terminal and Electron app, and above a full-screen window.
- How fast the launcher appears on your computers. 95 of 100 times have to stay within 80 milliseconds.
- Whether permissions and the test key survive an update that is signed with your certificate.
- Which way of locking the screen works on your macOS.
- Whether clicks go through on your screens with their real scale settings.
- Whether text recognition works on your PC without a package identity, and what Smart App Control does with an unsigned app.
- Whether a notification that comes due during sleep appears once.
