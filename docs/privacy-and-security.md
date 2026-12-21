# Privacy and security

A program that reads every key press has to be easy to trust. This page says what Wikkey
does with key presses, what it writes to disk, and how to check both.

## What happens to a key press

1. The system hands the key press to Wikkey.
2. The profile decides what it becomes: the same key, another key, several keys, or nothing.
3. The result goes back to the system, and the original is forgotten.

Nothing in that path writes to disk. Wikkey keeps in memory only what it needs to do the
work: which keys are down now, which layers are on, and the time of the last press. It
keeps one number for the Notes panel, the count of key events since it was opened. That
number does not say which keys they were.

The Try view shows the last key presses made in that view, so that a profile can be
checked. The list lives in memory, is never saved, and is cleared with "Start over" or when
the app quits.

## What is written to disk

| File | Holds |
| --- | --- |
| `profiles/*.json` | The profiles |
| `state.json` | Which profile is on, which panels are open, whether Wikkey is paused |
| `caps-lock-before.txt` (macOS) | Present only while Caps Lock is captured: what the system's key mapping was before, so that it can be put back |

All of it is in one folder: `~/Library/Application Support/Wikkey` on macOS,
`%APPDATA%\Wikkey` on Windows. Deleting the folder removes every trace of Wikkey's data.

With "Open at login" switched on, macOS gets one file,
`~/Library/LaunchAgents/com.slipperysign.wikkey.plist`, and Windows gets one value under
`HKCU\Software\Microsoft\Windows\CurrentVersion\Run`. Switching it off removes them.

## No network

Wikkey has no network code. It opens no connections, has no update check, no crash
reporter, no statistics. This is easy to check: the source uses no networking API, and the
project has no third-party dependencies that could bring one in.

```sh
cargo tree --workspace          # only the four crates of this repository
grep -rnE "TcpStream|UdpSocket|NSURLSession|WinHttp|URLSession" crates ipad
```

## Profiles cannot run anything

A profile is data: keys, texts and numbers. No action starts a program, opens a file or
runs a script, so a profile from someone else can do no more than change what keys type.
It can still be unwelcome: a profile could make a key type a text you did not expect. Look
at a profile in the editor, or try it in the Try view, before switching it on.

## Permissions

**macOS.** Wikkey needs the Accessibility permission. Without it macOS gives the app no
key presses at all. It asks for nothing else: no screen recording, no files, no contacts.
Synthetic key presses are sent through the same system service.

Caps Lock is a special case. macOS reports it as a state, not as a key that goes down and
up, so a profile that gives Caps Lock another job asks the system to deliver it as a spare
function key instead (`hidutil`, no administrator rights). The mapping is in effect only
while such a profile is on. It is removed when Wikkey pauses, quits or is sent a
termination signal. After a crash or a forced kill it is removed the next time Wikkey
starts, and it never survives a restart of the computer.

**Windows.** Wikkey installs a low-level keyboard hook, which needs no administrator
rights and no driver. Windows does not pass key presses on the sign-in screen, on the
administrator approval screen or in windows of programs that run as administrator to such
a hook.

**iPad and iPhone.** The keyboard does not ask for "Full Access". Without it the system
itself keeps the keyboard from the network and from other apps. The keyboard only reads the
boards and options its own app saved on the device, and keeps nothing that is typed.

## Password fields

On macOS, while a password field has the keyboard, the system delivers key presses to that
field only. Wikkey gets none of them, so keys are unchanged there and Wikkey never sees a
password typed into such a field. The Notes panel says when this is the case.

## The way out

Both Shift keys and Escape pressed together pause Wikkey. This is handled before the
profile is looked at and cannot be changed or switched off by a profile, so a profile that
makes the keyboard unusable can always be left.

## Reporting a problem

Please open an issue in the repository. For a security problem, describe what can go wrong
without publishing a working attack.
