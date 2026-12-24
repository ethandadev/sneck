# Milestone 0: one visit to both computers

About 12 minutes on the Mac and 8 on the PC. These are estimates, because nobody has done it yet. You install a small test app, follow what it says and paste two short results into the chat.

The test app is installed as Sneck, in the place and with the identity of the later app. That is the point: it shows whether permissions and updates will work.

## Before you start

- The two test builds must be published. The last section says how.
- On the Mac you need a certificate to sign with. [Installing Sneck](../install.md) explains it under "Once, before the first install". That takes longer than the visit, so do it on another day if you have none.
- If your certificate is a Developer ID, save your sign-in for Apple's notary service first, as [With a Developer ID](../install.md#with-a-developer-id) says. Apple then checks both builds, and each check can take a few minutes. To avoid that, add `--identity "Apple Development"` to both lines for the Mac if you also have such a certificate. Use the same one for both builds.
- Quit other launchers and any other app that opens with Option+Space, or with Alt+Space on Windows. macOS does not tell Sneck about them. Both would open at once, and the paste tests would fail because of that.
- Any text you have copied is put back after each test. Still, copy nothing you cannot copy again.
- Connect the screens you normally use. Screens with different scale settings are the interesting case.

## Mac

1. Open Terminal and paste:

   ```
   curl --disable --proto '=https' -fLO https://raw.githubusercontent.com/ethandadev/sneck/main/scripts/install/install-macos.sh
   bash install-macos.sh --version 0.0.1
   ```

   If macOS asks to use your signing key, choose Always Allow.
2. The app opens by itself. Go through the tests in order. Each one says first what it does and what it changes, and you can skip or repeat it. The result keeps every try.
3. In the test "Update", the app shows a line for Terminal. It installs the second build, which opens by itself and goes on where you were.
4. The last test locks the screen. Unlock it as usual.
5. On the last page choose Copy and paste the result into the chat. Then choose Clean up and close the window. That ends the app, so its icon has to leave the Dock. If it stays there, write that in the chat.

## Windows PC

1. Open Terminal normally, not as administrator, and paste:

   ```
   curl.exe --disable --proto "=https" -fLO https://raw.githubusercontent.com/ethandadev/sneck/main/scripts/install/install-windows.ps1
   powershell -ExecutionPolicy Bypass -File install-windows.ps1 -Version 0.0.1
   ```

2. The app opens by itself. Go through the tests in order.
3. In the last test, "Update", the app shows a line for Terminal. It installs the second build. The app closes and opens again by itself, and your results are still there.
4. On the last page choose Copy and paste the result into the chat. It should begin with "Sneck visit, build 0.0.2". Then choose Clean up and close the window. That ends the app. Open Task Manager with Ctrl+Shift+Esc and look for Sneck. If it is still there, write that in the chat.

## What a result means

- **Pass** means that the test saw everything it is about.
- **Fail** means that something went wrong.
- **Not proved** means that the test ran but did not see enough, for example because you stopped it or because the computer was awake. It says nothing about whether Sneck works. Repeat it if you can.

## Four things to know

- **In full screen the test page covers the app.** When the test is over, the page says: "The test is over. Leave full screen with Control+Command+F and go back to Sneck". On Windows it is F11.
- **In the Electron test**, everything in the field you click is copied for a moment, to see whether it is empty. Use a new, empty document. The test pastes one word that starts with `sneck-` before the run. If the app asks for the hotkey again after that, go on in the same document.
- **Notification, short sleep** is optional. It adds about 3 minutes on each computer. Skip it if you are short of time. On Windows, wake the PC within 5 minutes, because Windows drops the notification after that.
- **If you use a clipboard manager**, look at its history after the browser test. Text that starts with `sneck-` should not be there. If it is, say so in the chat. After the Electron test it may be there, and you can delete it.

## If something goes wrong

| What you see | What to do |
|---|---|
| A test ends with "not passed" or "not proved" | That is a result too. Go on, or repeat it if you moved the mouse or pressed a key |
| The hotkey does nothing | Choose "Stop this test" in the app and answer the question. That is a result too |
| The test does not stop | Press the hotkey once. It stops before the next paste. Closing the window of the app ends everything too |
| The browser stays in full screen | Press Control+Command+F, or F11 on Windows, and go back to Sneck |
| Keys do something strange after the app has closed | Press and release Option, Control and Command once, or Alt and Ctrl on Windows. The app may have ended while it held one down |
| Windows blocks the app, or the script says that Smart App Control is on | Stop there, change nothing, and write "Smart App Control is on" in the chat |
| The Mac script says that it may not replace Sneck | Allow Terminal in System Settings, Privacy & Security, App Management, then run the line again |
| The app closes or hangs | Open Sneck again. It notes the test in which it ended and goes on there. If it does not open, send the file `sneck-visit.txt` from your home folder |
| The app says that it cannot read the clipboard | Follow the page. On a Mac the setting is in System Settings, Privacy & Security, Paste from Other Apps |
| The app says that what you had copied is not back yet | Choose Try again. Sneck still has it. If you give up, it is lost, and the result says "clipboard NOT PUT BACK" |
| What you had copied is gone, and the app did not say so | Write that in the chat. The result may say "put back in part" or "was empty" |

## What stays on the computer

Clean up removes the test key, the test notification and the saved state. These stay:

- The test app, until you install Sneck. On a Mac also its permissions, which Sneck needs too.
- The result file `sneck-visit.txt` and the install script, both in your home folder. You can delete them.

The result holds numbers, pass or fail for each try and system versions. It has no window titles, names, paths or text of yours.

## What this visit does not test

The visit is short, so these wait for the milestone that builds them:

| Not tested | Milestone |
|---|---|
| Pasting into a window that runs as administrator on Windows, which ignores keys from normal apps | 1 |
| Holding the hotkey down on Windows | 1 |
| Opening the launcher 10 times after it was hidden for 10 minutes, and 3 times after sleep | 1 |
| Password fields on a Mac, where macOS keeps keys from other apps | 1 |
| The message that asks you to press the keys yourself. The test app has none. It leaves such a paste out, so the test cannot pass, and it fails after the third one | 1 |
| A timer that comes due during more than 5 minutes of sleep on Windows. Windows drops scheduled notifications then, so timers need a check of their own at waking | 2a |

## For the people who build Sneck

**Publish the two builds:** in GitHub Actions, start "Release" on main with the option for the test app. It builds 0.0.1 and 0.0.2, checks both on macOS and Windows, and publishes them as prereleases. To publish them again after a fix, delete both releases together with their tags first.

**What GitHub's machines test as well**, with `sneck --check` after every relevant push (`native.yml`) and before publishing:

| Test | macOS | Windows |
|---|---|---|
| Node, esbuild and a native module start | Yes | Yes |
| What was copied comes back, also if the app ends in the middle, and a newer copy stays | Yes | Yes |
| The hotkey can be registered, and the launcher window draws | Yes | Yes |
| The function that locks the screen exists | Yes, without calling it | Not needed |
| What Windows says about notifications before and after the first one | Not needed | Yes |
| Clicks through the overlay | Only if the machine already allows Accessibility | Yes |
| Ten pastes into the browser and a terminal | Only if the machine already allows Accessibility | Yes |

The last three rows only report and never fail the build, because nobody has seen them run there yet.

**What only the visit can show:**

- Whether 50 pastes in a row reach the right window in your browser, terminal and Electron app, and above a full-screen window.
- How fast the launcher appears on your computers. 95 of 100 times have to stay within 80 milliseconds.
- Whether permissions and the test key survive an update that is signed with your certificate.
- Which way of locking the screen works on your macOS.
- Whether clicks go through on your screens with their real scale settings.
- Whether text recognition works on your PC without a package identity, and what Smart App Control does with an unsigned app.
- Whether a notification that comes due during a short sleep appears once.
- Whether closing the window ends the app. No automatic test covers it, so the last step of each list asks for a look.
- Whether the clipboard and the keys come back when the app is closed in the middle of a paste test.
