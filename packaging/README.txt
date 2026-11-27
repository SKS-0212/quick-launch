Quick Launch
============

A keyboard launcher that finds your coding projects, code files and editors.
Windows 10 or 11, 64 bit. Nothing else needs to be installed, and there is
nothing to set up.

The easy way: download quick-launch-windows-setup.exe and run it.
This zip holds the program alone: move quick-launch.exe to a folder where it
can stay, and double click it.

Windows may say "Windows protected your PC", because the program is not signed.
Choose "More info", then "Run anyway".

Use
---
Alt+Shift+Space   show or hide the search window
Type              search
Up / Down         move
Enter             open (projects with several editors show a list first)
Ctrl+Enter        choose what to open with
Esc               go back, or hide the window

What it finds
-------------
All your built-in drives are searched for coding projects and code files, and
the Start menu for editors and IDEs. USB and network drives are not searched
unless you add them.

The tray icon (near the clock, sometimes behind the ^ arrow) has Rescan,
Settings, Start with Windows and Quit.

Settings (optional)
-------------------
Choose Settings in the tray menu. The file explains each option, for example:

    folder|E:\Code      also search this place
    auto|off            search only the folders listed in the file

Save the file, then choose Rescan.

Files
-----
Settings, the saved search list and usage counts are kept in
%APPDATA%\quick-launch

Remove
------
Installed with setup: remove it in Windows Settings, Apps.
From the zip: turn off "Start with Windows", choose Quit, then delete
quick-launch.exe.
Delete %APPDATA%\quick-launch to remove your settings as well.
