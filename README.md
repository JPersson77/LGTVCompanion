# LGTV Companion

## Download and install instructions
**The installer for the latest version can be downloaded from the [Releases](https://github.com/JPersson77/LGTVCompanion/releases) page. Alternatively you can use Winget to install: `winget install LGTVCompanion`**

*The committment to quality and security is demonstrated by SLSA (Supply-chain Levels for Software Artifacts) Level 3 compliance*

[![SLSA3](https://img.shields.io/badge/SLSA-level%203-green?logo=data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAA4AAAAOCAMAAAAolt3jAAAABGdBTUEAALGPC/xhBQAAACBjSFJNAAB6JgAAgIQAAPoAAACA6AAAdTAAAOpgAAA6mAAAF3CculE8AAABMlBMVEXvMQDvMADwMQDwMADwMADvMADvMADwMADwMQDvMQDvMQDwMADwMADvMADwMADwMADwMQDvMQDvMQDwMQDvMQDwMQDwMADwMADwMQDwMADwMADvMADvMQDvMQDwMADwMQDwMADvMQDwMADwMQDwMADwMADwMADwMADwMADwMADvMQDvMQDwMADwMQDwMADvMQDvMQDwMADvMQDvMQDwMADwMQDwMQDwMQDvMQDwMADvMADwMADwMQDvMQDwMADwMQDwMQDwMQDwMQDvMQDvMQDvMADwMADvMADvMADvMADwMQDwMQDvMADvMQDvMQDvMADvMADvMQDwMQDvMQDvMADvMADvMADvMQDwMQDvMQDvMQDvMADvMADwMADvMQDvMQDvMQDvMADwMADwMQDwMAAAAAA/HoSwAAAAY3RSTlMpsvneQlQrU/LQSWzvM5DzmzeF9Pi+N6vvrk9HuP3asTaPgkVFmO3rUrMjqvL6d0LLTVjI/PuMQNSGOWa/6YU8zNuDLihJ0e6aMGzl8s2IT7b6lIFkRj1mtvQ0eJW95rG0+Sid59x/AAAAAWJLR0Rltd2InwAAAAlwSFlzAAAOwwAADsMBx2+oZAAAAAd0SU1FB+YHGg0tGLrTaD4AAACqSURBVAjXY2BgZEqGAGYWVjYGdg4oj5OLm4eRgZcvBcThFxAUEk4WYRAVE09OlpCUkpaRTU6WY0iWV1BUUlZRVQMqUddgSE7W1NLS1gFp0NXTB3KTDQyNjE2Sk03NzC1A3GR1SytrG1s7e4dkBogtjk7OLq5uyTCuu4enl3cyhOvj66fvHxAIEmYICg4JDQuPiAQrEmGIio6JjZOFOjSegSHBBMpOToxPAgCJfDZC/m2KHgAAACV0RVh0ZGF0ZTpjcmVhdGUAMjAyMi0wNy0yNlQxMzo0NToyNCswMDowMC8AywoAAAAldEVYdGRhdGU6bW9kaWZ5ADIwMjItMDctMjZUMTM6NDU6MjQrMDA6MDBeXXO2AAAAGXRFWHRTb2Z0d2FyZQB3d3cuaW5rc2NhcGUub3Jnm+48GgAAAABJRU5ErkJggg==)](https://slsa.dev)  

## Overview
LGTV Companion (LGTVC) controls LG WebOS TVs and is designed to be set-and-forget. It provides:

- **Automatic power management** of your webOS TV. The TV turns on and off with your PC as it starts, shuts down, restarts, enters a low-power mode or sits idle. In multi-monitor setups, it can also respond to changes in the Windows monitor topology.
- **A powerful command-line tool** for controlling the TV and changing most of its settings.
- **An API** that external scripts and applications can use for automation.

## Background
OLED TVs have become popular as PC monitors, but they lack a basic feature of regular monitors, i.e. turning on and off in response to power events in Windows. This matters especially for OLED panels, where leaving a static image on screen contributes to "burn-in", or more accurately, uneven pixel wear.

## What other people say
- *"That is a really janky solution. But... it WORKS!"* - Linus Tech Tips at [YouTube](https://youtu.be/4mgePWWCAmA?t=21m14s)
- *"OLED life saver"* - Way of the Wrench at [YouTube](https://youtu.be/qUiH_btH6NY)
- *"Yeah, that's nice..."* - my wife

## Installation and usage
### 1. Prepare your TV and network

- Turn on all TVs and make sure they are connected to your local network, by Wi-Fi or cable.
- Allow each TV to be turned on via the network. This is required **even if the TV is connected by cable**.
  - **Recent LG-models:** All Settings > General > Devices > External Devices > TV On With Mobile > Turn on via Wi-Fi
- In your router's settings, set a static DHCP lease for each TV so that its IP address never changes.

> 🔥 **Hot tip:** Set the TV's own automatic power-off to a long time, e.g. 8 hours, so it doesn't interfere with LGTV Companion. This setting is typically under All Settings > General > OLED Care > Device Self-Care > Energy Saving > Auto Power Off.

### 2. Install LGTV Companion

Download the latest setup package from the [releases page](https://github.com/JPersson77/LGTVCompanion/releases) and run it. It installs:

- the service (`LGTVsvc.exe`)
- the desktop user mode daemon (`LGTVdaemon.exe`)
- the user interface (`LGTV Companion.exe`)
- the command line interface (`LGTVcli.exe`)

### 3. Add and configure your TVs

1. Open **LGTV Companion** from the Windows Start menu.

<img width="1908" height="1030" alt="Screenshot main" src="https://github.com/user-attachments/assets/8cdec498-103f-4c4e-8048-431ea02e05d5" />

2. Click **Scan for devices** to find and add your TVs automatically. If a TV isn't found, click **Add manually**. A friendly name, IP and MAC-address is mandatory information.
3. Click the card of your newly added device to change additional settings per device.

<img width="1914" height="1030" alt="Screenshot device" src="https://github.com/user-attachments/assets/6d482666-d928-41da-b192-dd63e671f6de" />

4. Make sure **Automatically manage** is checked for each TV that should respond to power events (shutdown, restart, suspend, resume and idle).
5. Use the navigation bar to adjust other global settings and preferences.

<img width="2028" height="1030" alt="Screenshot general" src="https://github.com/user-attachments/assets/a886dbac-f6bc-43a4-852a-403ce88643b5" />

6. After adding a device or changing a setting you need to click Click **Apply** in the top bar to save the configuration and restart the service.

<img width="1670" height="114" alt="image" src="https://github.com/user-attachments/assets/762d6b34-e75d-4876-9d05-8f45d05097c0" />

7. Accept the pairing prompt that appears on each TV that was added.
8. Select **Test** on the device card to check that each TV turns off and on correctly.

**All systems are now GO!** :+1: You can close the user interface. The service keeps running in the background.

> 🔥 **Hot tip:** Click the **Learn more** links in the user interface for more information about each option.

> 🔥 **Hot tip:** **User Idle Mode** works separately from the Windows power options. It gives extra protection against burn-in and saves some power.

> **Is your Windows not in English?** If your language isn't in the built-in dictionary, open the shutdown settings and tick the words that mean the system is *restarting*, as opposed to shutting down. The service tells the two apart by reading an entry in the Windows event log, and that text is localised. You can help by [adding your language to the dictionary](https://docs.google.com/spreadsheets/d/1SNjYh7kt4aVhHg0ZjI3i96vCeOJZJS73o9Wl-OVEvzk/edit?usp=drive_link).

## Limitations

- **Pixel refresh:** Some LG OLED TVs can't always be turned on via the network while an automatic pixel refresh is running. On some models, you can hear a relay click when the refresh has finished and the TV has actually powered down. After that, LGTV Companion can turn it on again as usual.
- **Network connection:** The PC and the TV must both be connected to the network for the TV to be turned on or off.
- **Same subnet:** The PC and the TV should be on the same subnet/VLAN. The TV is turned on with a broadcast Wake-on-LAN "magic packet", which routers don't normally forward to other subnets. Workarounds exist, but they depend on your network equipment and are outside the scope of this application. If you need help, feel free to ask.

## Troubleshooting

### The TV doesn't turn on

Check these first:

- **Turn on via Wi-Fi** is enabled on the TV, even if it is connected by cable. See [Prepare your TV and network](#1-prepare-your-tv-and-network).
- The TV's IP and MAC addresses are correct in LGTV Companion.
- Your network isn't blocking Wake-on-LAN broadcasts. Some managed equipment and mesh-systems do.

If it still doesn't turn on:

- **The TV is connected by Wi-Fi:** Some users need to enable **Quickstart+** (models up to 2021) or **Always Ready** (2022 and later) and disable **HDD Eco Mode**, so the TV's network adapter stays active. Generally speaking, accessing the network via cable has fewer issues.
- **The network went down while the TV was off**, e.g. after a router restart, firmware update or power outage: The TV may not reconnect by itself, whether it uses Wi-Fi or a cable. Turn it on manually once so that it can reconnect.
- **The TV doesn't respond to changes in the Windows monitor topology:** Make sure **Always Ready** is enabled (2022 and later models).
- **The TV was turned off with the remote or by its own Auto Power Off:** You may sometimes need to turn it back on with the remote.

> 🔥 **Hot tip:** Let LGTV Companion handle the power instead of the remote, and set the TV's Auto Power Off to longer than your typical PC session.

### The TV doesn't turn off

The most likely causes are:

- **Wrong IP address:** Check the address in LGTV Companion, and make sure the TV has a static DHCP lease in your router's settings.
- **Missing pairing key:** Remove the TV in the user interface, click **Apply**, then add it again to force a new pairing. Accept the prompt on the TV.

> 🔥 **Hot tip:** Still stuck? Enable the built-in logger and check its output. It often shows what is going wrong.

## System requirements

- Windows 10 or 11. Any potato that runs it is fine.
- A local area network (LAN)

## Command-line arguments

`LGTV Companion.exe` and `LGTVcli.exe` accepts hundreds of command-line arguments for controlling the application and your TVs. See the [command-line documentation](https://github.com/JPersson77/LGTVCompanion/blob/master/Docs/Commandline.md).

## Contributing and AI usage

Contributions are welcome. Please report bugs and suggest features in the [issue tracker](../../issues). For anything bigger than a small fix, open an issue first so we can agree on the approach before you spend time on it.

Using AI tools to write code for this project is fine, for me and for contributors. What matters is the quality of the code, not how it was written.

**Please note** I don't merge it until I understand every line well enough to maintain it and to be confident it does nothing it shouldn't. If something breaks, that's on me and not the tool.

When you open a pull request:
- Keep it focused on individual changes.
- Make sure you know what your change does, and describe how you tested it.
- If AI wrote a substantial part of it, mention that.
  
## License
Copyright © 2021-2027 Jörgen Persson

Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated documentation files (the "Software"), to deal in the Software without restriction, including without limitation the rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and to permit persons to whom the Software is furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.

## Discussions
Discord: https://discord.gg/7KkTPrP3fq

Please use the Github issue tracker for potential bug reports and/or feature requests

## Thanks to
- Boost libs - Boost and Beast https://www.boost.org/
- @nlohmann - Niels Lohmann, author of JSON for Modern CPP https://github.com/nlohmann/json
- @chros73 - for thorough documentation of the api https://github.com/chros73
- @Maassoft - for initial help with understanding the WebOS comms - https://github.com/Maassoft
- @mohabouje - Mohammed Boujemaoui - Author of WinToast https://github.com/mohabouje/WinToast
- OpenSSL - https://www.openssl.org/
- Vcpkg - https://github.com/microsoft/vcpkg
- SignPath - Free code signing for OpenSource projects https://signpath.io
- Winsider - Native API headers https://github.com/winsiderss/phnt
- Contributors
- Donors and supporters

## Code Signing Policy
Free code signing provided by [SignPath.io](https://about.signpath.io/), certificate by [SignPath Foundation](https://signpath.org/)

## Privacy Policy
This program will not transfer any information to other networked systems. It communicates with the TVs you configure over your local network. It may also contact GitHub to check for and download updates.

## Donations
LGTV Companion is free software, but your support is appreciated. You can donate through [GitHub Sponsors](https://github.com/sponsors/JPersson77) or [PayPal](https://www.paypal.me/jpersson77). Both require an account. 

[![Sponsor on GitHub](https://img.shields.io/badge/Sponsor_on_GitHub-EA4AAA?style=for-the-badge&logo=githubsponsors&logoColor=white)](https://github.com/sponsors/JPersson77)
[![Donate with PayPal](https://img.shields.io/badge/Donate_with_PayPal-003087?style=for-the-badge&logo=paypal&logoColor=white)](https://www.paypal.me/jpersson77)

## Copyright
Copyright © 2021-2027 Jörgen Persson
