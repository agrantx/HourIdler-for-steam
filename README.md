<img src="logo.png" width="128">

# HourIdler

A simple Steam hour idler written in Rust. Games are not launched, Steam just counts the time.

![Screenshot](screenshot.png)

## Features
- Installed games list, search, start by ID
- Up to 32 games at once, timers, auto-stop
- English and Russian, System / Dark / Light themes
- Start with Windows and resume farming

## How to use
1. Download `HourIdler.exe` from [Releases](https://github.com/agrantx/HourIdler-for-steam/releases/latest).
2. Open Steam and log in.
3. Run the app and pick your games.

Requires Windows 10/11 (64-bit) and Steam.

## Is it safe?
- It never asks for your Steam password.
- It uses the Steam client already installed on your PC.
- Settings are stored in `%APPDATA%\HourIdler\config.txt`.
- "Start with Windows" adds one registry entry, you can turn it off anytime.
- The exe is unsigned, so SmartScreen may warn you.

## Disclaimer
Idling goes against the spirit of Steam rules. Use at your own risk. Not affiliated with Valve.
