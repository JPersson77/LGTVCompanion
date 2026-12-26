# LGTV Companion

## Download and install instructions
**The installer for the latest version can be downloaded from the [Releases](https://github.com/JPersson77/LGTVCompanion/releases) page. Alternatively you can use Winget to install: `winget install LGTVCompanion`**

[![SLSA3](https://img.shields.io/badge/SLSA-level%203-green?logo=data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAA4AAAAOCAMAAAAolt3jAAAABGdBTUEAALGPC/xhBQAAACBjSFJNAAB6JgAAgIQAAPoAAACA6AAAdTAAAOpgAAA6mAAAF3CculE8AAABMlBMVEXvMQDvMADwMQDwMADwMADvMADvMADwMADwMQDvMQDvMQDwMADwMADvMADwMADwMADwMQDvMQDvMQDwMQDvMQDwMQDwMADwMADwMQDwMADwMADvMADvMQDvMQDwMADwMQDwMADvMQDwMADwMQDwMADwMADwMADwMADwMADwMADvMQDvMQDwMADwMQDwMADvMQDvMQDwMADvMQDvMQDwMADwMQDwMQDwMQDvMQDwMADvMADwMADwMQDvMQDwMADwMQDwMQDwMQDwMQDvMQDvMQDvMADwMADvMADvMADvMADwMQDwMQDvMADvMQDvMQDvMADvMADvMQDwMQDvMQDvMADvMADvMADvMQDwMQDvMQDvMQDvMADvMADwMADvMQDvMQDvMQDvMADwMADwMQDwMAAAAAA/HoSwAAAAY3RSTlMpsvneQlQrU/LQSWzvM5DzmzeF9Pi+N6vvrk9HuP3asTaPgkVFmO3rUrMjqvL6d0LLTVjI/PuMQNSGOWa/6YU8zNuDLihJ0e6aMGzl8s2IT7b6lIFkRj1mtvQ0eJW95rG0+Sid59x/AAAAAWJLR0Rltd2InwAAAAlwSFlzAAAOwwAADsMBx2+oZAAAAAd0SU1FB+YHGg0tGLrTaD4AAACqSURBVAjXY2BgZEqGAGYWVjYGdg4oj5OLm4eRgZcvBcThFxAUEk4WYRAVE09OlpCUkpaRTU6WY0iWV1BUUlZRVQMqUddgSE7W1NLS1gFp0NXTB3KTDQyNjE2Sk03NzC1A3GR1SytrG1s7e4dkBogtjk7OLq5uyTCuu4enl3cyhOvj66fvHxAIEmYICg4JDQuPiAQrEmGIio6JjZOFOjSegSHBBMpOToxPAgCJfDZC/m2KHgAAACV0RVh0ZGF0ZTpjcmVhdGUAMjAyMi0wNy0yNlQxMzo0NToyNCswMDowMC8AywoAAAAldEVYdGRhdGU6bW9kaWZ5ADIwMjItMDctMjZUMTM6NDU6MjQrMDA6MDBeXXO2AAAAGXRFWHRTb2Z0d2FyZQB3d3cuaW5rc2NhcGUub3Jnm+48GgAAAABJRU5ErkJggg==)](https://slsa.dev)  *The committment to quality and security is demonstrated by SLSA (Supply-chain Levels for Software Artifacts) Level 3 compliance*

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

- the service (`LGTVsvc.exe`), which it also starts
- the user interface (`LGTV Companion.exe`)
- the desktop user mode daemon (`LGTVdaemon.exe`)
- the command line interface ("LGTVcli.exe")

### 3. Add and configure your TVs

1. Open **LGTV Companion** from the Windows Start menu.

<img width="1908" height="1030" alt="Screenshot main" src="https://github.com/user-attachments/assets/8cdec498-103f-4c4e-8048-431ea02e05d5" />

2. Click **Scan for devices** to find and add your TVs automatically. If a TV isn't found, click **Add manually**.
3. Click the card of your newly added device to change additional settings per device.

<img width="1914" height="1030" alt="Screenshot device" src="https://github.com/user-attachments/assets/6d482666-d928-41da-b192-dd63e671f6de" />

4. Make sure **Automatically manage** is checked for each TV that should respond to power events (shutdown, restart, suspend, resume and idle).
5. Use the navigation bar to adjust other global settings and preferences.

<img width="2028" height="1030" alt="Screenshot general" src="https://github.com/user-attachments/assets/a886dbac-f6bc-43a4-852a-403ce88643b5" />

6. After adding a device or changing a setting you need to click Click **Apply** in the top bar to save the configuration and restart the service.
7. Accept the pairing prompt that appears on each TV that was added.
8. Select **Test** on the device card to check that each TV turns off and on correctly.

**All systems are now GO!** :+1: You can close the user interface. The service keeps running in the background.

> 🔥 **Hot tip:** Click the **Learn more** links in the user interface for more information about each option.

> 🔥 **Hot tip:** **User Idle Mode** works separately from the Windows power options. It gives extra protection against burn-in and saves some power.

> **Is your Windows not in English?** If your language isn't in the built-in dictionary, open the shutdown settings and tick the words that mean the system is *restarting*, as opposed to shutting down. The service tells the two apart by reading an entry in the Windows event log, and that text is localised. You can help by [adding your language to the dictionary](https://docs.google.com/spreadsheets/d/1SNjYh7kt4aVhHg0ZjI3i96vCeOJZJS73o9Wl-OVEvzk/edit?usp=drive_link).

## Limitations
- Some LG OLED displays can sometimes not be turned on via network when an automatic pixel refresh is being performed. You can on some models hear an internal relay click after the pixel refresh, when the display is actually powered down, at which point it can be turned on again at any time by this application.
- The WebOS device can only be turned on/off when the PC and the device are both connected to a network. 
- The TV cannnot be on a different subnet/VLAN from your PC. This is because the TV is powerd on by means of broadcasting a magic packet, aka Wake-on-lan, which is restricted to layer 2, i.e. same subnet only. There are ways to bypass this limitation but it is outside the scope of this application, even though you can probably make it work. Let me know if you need help to make it work for you.

## Troubleshooting
*If your display has trouble powering on*, these are the things to check first:
- "Turn on via WiFi" must be enabled in the TV configuration, regardless of using WiFI or Ethernet. Read more under "1. Important prerequisites" above.
- When connecting the TV via Wi-Fi it seems some users must enable "Quickstart+" (up to 2021 models) or "Always ready" (2022 and forward models) and disable "HDD Eco mode" to avoid the NIC becoming inactive. (physical network cable does not seem to need this)
- Confirm that the device is properly configured (i e IP and MAC) and try to use one of the other wake-on-lan network options, primarily use option two, send to IP-address.
- Ensure the network is not dropping WOL-broadcasts.
- If the connection between the TV and the Router and/or access point is lost for any reason (e.g. router reboot, power outage, firmware update, etc.) while the TV is off, the TV might not automatically reconnect and therefore won't react to attempts to turn it on via Wi-Fi or Ethernet. You may therefore need to turn the TV on manually at least once so that it can reconnect to your network.
- In case of issues with devices not turning on in response to changes in the windows monitor topology configuration ensure that "Always ready" (2022 and forward models) is enabled.
- Also note that a manual power off via remote and/or automatic display power off (Settings->General->OLED Care->Device Self-Care->Energy Saving->Auto Power off) can sometimes cause a situation where you also need to power on the display with the remote. 

🔥HOT TIP! Aim to configure the app to cover your use case and let the remote be, and also set a long enough timeout for the device built-in automatic power-off to never interfere with the length of your typical session with the PC.

*If your display has trouble powering off* it is most likely because:
- The IP configuration might be erroneous. Verify the configuration and make sure the TV has a static DHCP lease in your routers admin pages.
- The application has not yet received a pairing key. Try removing the device in the UI, click apply and then re-add the device to force re-pairing.

🔥HOT tip! Enable the built in logger and check the output, it can be very useful for understanding potential issues with the functionality.

## System requirements
- The application must be run in a modern windows environment, and any potato running Windows 10 or 11 is fine.
- A Local Area Network (LAN)

## Commandline arguments
 'LGTV companion.exe" can accept hundreds of command line arguments for controlling the application and managed devices. Please see the documentation for all command line arguments here: [Command line documentation](https://github.com/JPersson77/LGTVCompanion/blob/master/Docs/Commandline.md)

## License
Copyright © 2021-2026 Jörgen Persson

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
This program will not transfer any information to other networked systems

## Donations
This is free software, but your support is appreciated and there is a donation page set up over at PayPal. PayPal allows you to use a credit- or debit card or your PayPal balance to make a donation.

[![paypal](https://www.paypalobjects.com/en_US/i/btn/btn_donateCC_LG.gif)](https://www.paypal.me/jpersson77)

## Copyright
Copyright © 2021-2026 Jörgen Persson
