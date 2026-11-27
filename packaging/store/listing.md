# Microsoft Store listing

Copy these into Partner Center. Check them before you submit.

## Product name

Quick Launch (if it is taken: "Quick Launch for Code" or "DevQuick Launch")

## Category

Developer tools

## Price

Free

## Privacy policy URL

https://github.com/SKS-0212/quick-launch/blob/main/PRIVACY.md

The page exists only after the repository is public and pushed.

## Support contact

https://github.com/SKS-0212/quick-launch/issues

## Short description

Find your coding projects, code files and editors, and open them from the keyboard.

## Description

Quick Launch is a keyboard launcher for developers. Press Alt+Shift+Space, type a few letters of a name, and press Enter.

There is nothing to set up. Quick Launch searches your built-in drives for coding projects and code files, and finds the editors in your Start menu. A project opens in the editor you choose, and the one you use most moves to the top.

Everything stays on your PC. Quick Launch does not send anything over the internet.

## Features

- Finds Rust, Flutter, Node, Python, Java and Go projects
- Finds code files and installed editors and IDEs
- Matches a few letters, such as the first letters of each word
- Opens a project with the editor you pick, most used first
- Opens code files in an editor, and never runs a script by opening it
- Lives in the tray, with a keyboard shortcut to show and hide it
- Works offline

## Search terms

launcher, developer tools, projects, editor, IDE, search, keyboard

## Why the app needs runFullTrust

Quick Launch is a classic desktop program. It lists file names on the user's drives to find coding projects, registers a global keyboard shortcut, shows a tray icon, and starts the editor the user selects. These need full trust.

## Notes for certification

No account is needed. After starting, the app searches the drives for a few seconds. Press Alt+Shift+Space to show or hide the window. To test without a coding project, type the name of an installed editor, such as "Visual Studio". The app stays in the tray; choose Quit in the tray menu to close it. Starting with Windows is off by default and is controlled in Windows Settings, Apps, Startup.

## Images

- Logo, 300 x 300: `packaging\store\logo-300.png`
- Screenshots, at least one, 1366 x 768 or larger: run `scripts\store-screenshots.ps1`
