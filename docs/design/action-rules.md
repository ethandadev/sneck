# Rule changes from the final action review

- What counts. Add: "The inline calculator covers arithmetic and percentages only. Typing a unit, currency, time zone, date, timestamp, number base, or color conversion shows the answer of the matching action (17, 20, 22, 55, 56, 61, 62). Nothing goes online while you type. Action 62 uses saved rates until you press Enter, and 70 sends only on Enter."
- Change level. Replace its meaning with: "Alters a setting, file, app, or device, saves something you asked to keep, opens another program, or types into another app. Every Paste and Save button is Change. Asking one app to close is Change. Closing several at once, or forcing one, is Destroy." The section 1 wording does not cover 50 to 54, 57, 59, 74 or 76.
- The build test for Read. Add: "Search ranking, downloaded rates and weather, recent weather places, and anything kept only in memory do not count as a change." Otherwise 62, 70, 71, 84 and 88 fail it.
- Section 16 levels become: Destroy for 31, 33, 36, 40, stopping in 24, and force quit in 35. Change for 6, 26 to 30, 32, 34, 41 to 47, 50 to 54, 58, 59, quitting in 35, moving copies in 49, edits in 57, saving in 12 and 65, saving lists in 74, and watering in 76. All else is Read. Drop 88 from the Change list. If 49 cannot block permanent deletion, its removal step becomes Destroy.
- Permissions. Add: "On macOS, reading selected text and every Paste button need Accessibility on macOS 26, called Device Control and Data Access before 27.3 and System & App Protection Override from 27.3. Without it, typing, the clipboard, and Copy still work." Only row 6 repeats this. The registry still declares it for each operation.
- Reading the selection. Section 1 reads it each time the launcher opens. Change this for macOS 27.3 and later: read it only when you pick an action that needs text. Apple's 27.3 notes describe an indicator while one app controls another, and its support page describes an Ask First choice for each app (https://support.apple.com/en-au/149699).
- Capturing the front folder. Section 1 captures it when the launcher opens, but row 41 says opening must never cause a prompt. Settle it as: "At opening, note the front app and window. Read the Finder folder or selection then only if Automation is already allowed, otherwise when the action runs."
- Input. Add: "Action 6 uses only the clipboard, and 7 uses clipboard history. Of the funny actions, only 83 and 91 to 95 read the selection or clipboard."
- Output. Keep "Only action 6 pastes by itself" and add "No action copies by itself." Do not add the exception for 42, 67 and 68 that two reviews proposed. Action 42 has a new job, and 67 and 68 now show the result first.
- Network. Replace with: "Only actions 62 and 70 contact the internet. File actions skip cloud-only files and say how many. Version one cannot download them for you." Also state that WebView2 on Windows still sends Microsoft required diagnostic data, so the launcher never claims that nothing leaves the computer.
- Funny actions. Replace the sentence about scores with: "They may keep saved lists and plant progress in the launcher's own database. Only 74 and 76 save anything."
- Keyboard focus. Section 6 says window D never takes focus, but the picker for 67 and 68 must react to Esc. Change it to: "Overlays for 97 and 98 never take focus. The screen picker for 66 to 68 takes the keyboard until you click or press Esc, then gives it back." Also state that the launcher hides when you click another app, because 89 depends on it.
- AI list in section 5. Not offered: 67, 68, 75 to 79, 82, 88, 89, 96, 98. Always ask, even with Read relaxed: 7, 14, 16 for files, 24, 37 to 39, 48, 49, 54, 57, 59, 62, 64, 66, 70, 94 with beeps, 97, 99.
- Data in section 2. Add to the database list: timers, stopwatch and work sessions, tracked time, saved lists, the plant, weather places, currency rates, the rename undo list, and the earlier volume and microphone state. Change the last line to: "Never written: text typed into an action's input box, unless saving it is that action's job."
- Milestones. Move 59 to batch B4 (2a) and 64 to B1 (2b). Batch A4 becomes 55 to 58, 60, 61, 63, 65, 69. Batch A6 no longer needs storage. Milestone 1 then has 58 actions, not 60. The full count is 58 + 9 + 17 + 16 = 100.
- Ready state. Give each operation its own planned or ready state. File hashing in 16 and beeps in 94 depend on work in 2c, while the rest of both actions ships in milestone 1.
- Titles that differ by system. Rows 33 and 40 show one name on each system, so the unique title and length checks must cover both names.
- Install scripts in task 0.6. On Windows, add a Start menu shortcut with an app ID and toast activator for alerts in 51, 53 and 54, and a small signed identity package for 68. Test both early. On the Mac, include the Automation usage text and the Apple Events entitlement.
- Test sources. Use NIST example files for SHA and RFC 1321 for MD5, because FIPS 180-4 holds no test values. Compile the seeded generator into tests only, and prove that 15 and 69 use the system's secure source. Use our own small shuffle and pick step for the other random actions, because the rand crate may change its output between versions.
- Test for 67 has the wrong expected text. It shares action 20's formatter, which writes spaces, so expect rgb(51 102 204) and hsl(220 60% 50%), not commas. Add to the shared formatter: drop trailing zeros. For 100, measure the 100 ms when the message is added, because the chosen design fades results in over 240 ms.
- Copy check and credits. Fail on a title over 32 characters, a description over 80, an em dash, en dash or semicolon, UK spelling, or these names in visible text: Pomodoro, Magic 8, TypeRacer, Zalgo, SpongeBob, Diceware, whatthecommit. Keep notes out of result rows. Add source and attribution fields for 23, 55, 62, 65, 66, 69, 70 and 92. Change the plan's own UK spellings, such as Behaviour, licence and recognised.

## Not yet verified

- I recomputed the numeric, date, encoding, hash and text results in Python 3.13 and Node with ICU 78.3, not in the Rust crates the plan names. The only mismatch was the format in action 67. Tests that use a fake system were checked for logic only.
- Row text for my scripted checks came from this workflow's own journal, which holds the same 100 rows.
- macOS 27.3: whether only reading selected text shows the indicator or triggers Ask First, and what the launcher is told when just some apps are allowed. The paste behavior rests on two developers testing beta 2.
- macOS 27.3 dropped the settings link for Full Disk Access. I found no source saying whether a link straight to System & App Protection Override works, so the permission screen needs written steps as a fallback.
- Whether macOS 27 asks before clipboard reads by default. It affects every text action and clipboard history.
- Action 26: whether keeping the screen on stops automatic locking on a Mac, and whether it avoids the Windows battery limit.
- Action 27: the private Mac lock call has no report for 26.5 or 27.3.
- Action 28: starting Modern Standby by turning the display off is inferred, not documented by Microsoft.
- Action 29: whether switching by hand turns off Auto on macOS.
- Action 31: the three Mac restart, shut down and log out events on 26.5 and 27, and whether they ask for Automation.
- Action 33: Finder shows items from other drives and iCloud Drive together, according to one independent article. Whether emptying clears the iCloud part is not confirmed.
- Action 34: naming the blocking app through Windows event 225 rests on community sources.
- Action 40: whether a restart really stops a copy, and whether folder windows return. Keep Destroy until tested.
- Actions 41 to 47 and 50: finding the active File Explorer tab follows Microsoft's PowerToys source, not formal documentation.
- Actions 25 and 47: the saphyr and lopdf crates were read, not run. Real scanned PDFs, YAML merge keys and the alias limit need tests first.
- Action 48: whether Windows folder listings report the reduced size of sparse files.
- Actions 51, 53, 54 and 59: how soon alerts appear after Modern Standby, whether toast buttons work without a packaged app, and whether suspend events match the real time asleep.
- Action 68: whether a small identity package is enough for Windows text recognition, and the license of the bundled ocrs models.
- Actions 97 and 98: whether clicks pass through a web-based overlay on both systems. Prototype this first.
- Limits such as 50 timers, 10,000 UUIDs, 100 dice, 8 accents and 100 megapixels are design choices, not sourced facts. No title has had a full trademark check.
