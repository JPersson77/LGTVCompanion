#pragma once

// Help texts shown by the "Learn more" links.
// Kept in one place so they can move to a shared file in Common\ eventually
namespace strings
{
	inline constexpr wchar_t HelpDevice[] =
		L"The name is shown in the app and used to refer to the TV in commands and scripts.\n\n"
		L"The IP address and MAC addresses identify the TV on your network. If the scan found the wrong values, check them in the TV's network settings. Both are required: the IP address to connect, the MAC addresses to wake the TV.\n\n"
		L"Tip: give the TV a fixed IP address (a DHCP reservation in your router), so it doesn't change after a restart.";

	inline constexpr wchar_t HelpNetwork[] =
		L"The TV is powered on with Wake-on-LAN packets. Automatic works on most systems. Try another option only if the TV doesn't power on.\n\n"
		L"\u2022 TV's IP address: sends the packet directly to the TV.\n"
		L"\u2022 Subnet broadcast: sends to your local network.\n"
		L"\u2022 Broadcast (255.255.255.255): send to the global broadcast address. May fail on PCs with several network adapters (e.g. VPN), because the packet may go out on the wrong one.\n\n"
		L"If the subnet mask isn't detected correctly, find it with \"ipconfig /all\" in a command prompt. \n\nIf the PC has several network adapters, you can also manually choose which one sends the packets.";

	inline constexpr wchar_t HelpConnection[] =
		L"Keep connection open: \"Connect for each command\" typically works well for most systems but letting the app stay connected while the TV is on makes commands faster. Keeping the connection open may however cause issues if the network is intermittently unavailable, e.g. a laptop in modern standby or an unstable Wi-Fi connection.\n\n"
		L"Keep-alive checks the connection every 60 seconds, so a dropped connection is noticed sooner. Use it if the connection drops while the TV is idle.\n\n"
		L"Firmware: choose \"2023+ (SSL)\" unless the TV runs firmware from 2022 or older.";

	inline constexpr wchar_t HelpSourceInput[] =
		L"HDMI input for PC: the input this PC is connected to.\n\n"
		L"Don't power off when the TV is used for other things: the TV isn't powered off or blanked while you're using another input, e.g. while watching Netflix or playing on a console.\n\n"
		L"Switch to the PC's HDMI input: when the app powers on the TV, it also switches to the PC's input. Increase the delay if the TV ignores the switch because it isn't ready yet.";

	inline constexpr wchar_t HelpShutdownTiming[] =
		L"Sets when the app acts during a Windows shutdown or restart. Default works on most systems.\n\n"
		L"\u2022 Early: the app is notified earlier in the shutdown, which leaves more time to reach the TV. Try it if the TV doesn't power off when the PC shuts down. Restarts are detected less reliably.\n"
		L"\u2022 Delayed: the app waits about 4 seconds before acting, which gives Windows time to report whether it is a restart. Try it if the TV powers off when the PC restarts. Shutdown takes a few seconds longer.\n\n"
		L"If the TV powers off during a restart and Windows is not in English, check Restart detection below first.";

	inline constexpr wchar_t HelpRestartStringsAutomatic[] =
		L"Windows writes an entry in its event log when the PC shuts down or restarts. The app reads that entry to tell the two apart, so the TV powers off on shutdown but stays on during a restart.\n\n"
		L"The app knows the words Windows uses on this PC, so nothing needs to be set up.";

	inline constexpr wchar_t HelpRestartStringsManualFlyout[] =
		L"Windows writes an entry in its event log when the PC shuts down or restarts. The app reads that entry to tell the two apart, so the TV powers off on shutdown but stays on during a restart.\n\n"
		L"Windows on this PC uses a language the app doesn't know yet. Select every word or phrase in the list that means \"restart\" (for example \"Neustart\" in German), and clear the others. Until this is set, the TV may power off when the PC restarts.\n\n"
		L"You can help add this language to a future version: use the link below to submit the words in a Google Sheet.";

	inline constexpr wchar_t HelpRestartStringsManual[] =
		L"This application depend on localised events in the windows event log to determine whether a reboot or shutdown was initiated by the user.\n\n"
		L"It seems the OS on this system is localised in a language not yet managed by the application and the user must therefore assist with manually indicating which word or phrase that refers to the system restarting.\n\n"
		L"Please put a checkmark for every word or phrase that refers to 'restart' or 'reboot' in the list and make sure that the other checkboxes in the list are unchecked.\n\n"
		L"Do you want to contribute to automatic detection of this language in a future release? Please press \"Yes\" to open a google sheet where you can submit your input.";

	inline constexpr wchar_t HelpPowerOn[] =
		L"The power on timeout sets the maximum number of seconds the app will attempt to power on devices. Please consider increasing this value if your PC needs more time to establish contact with the WebOS-devices during system boot.";
	inline constexpr wchar_t HelpUpdates[] =
		L"The option to automatically notify of-, or silently install, new versions of the application ensure that LGTV Companion is up-to-date.";

	inline constexpr wchar_t HelpLogging[] =
		L"The log records what LGTV Companion does, such as power events and the commands sent to each TV.\n\n"
		L"Debug records the most detail: set it before you reproduce a problem, and include the log when you report an issue. For everyday use, \"Info, warnings and errors\" is enough.\n\n"
		L"The daemon's log, at the bottom of the page, is only kept while the daemon runs.";

	inline constexpr wchar_t HelpUserIdle[] =
		L"User idle mode blanks the TV screen (the picture turns off, the TV stays on) when there has been no input from keyboard, mouse or game controllers for the set time. Any input brings the picture back.\n\n"
		L"Windows' screen saver and power plan also detect when the PC is idle, but games, media players, browsers and other software can keep them from kicking in. User idle mode only looks at your input, so it is a more aggressive screen and power saver.\n\n"
		L"Fallback input detection: in addition to its own input detection, the app asks Windows when the last input was. Some background software makes this look like constant input, so the screen is never blanked; disable the fallback if that happens. Some virtual or remote desktops need the fallback, so keep it enabled with them.";

	inline constexpr wchar_t HelpBlankingExceptions[] =
		L"Choose when the screen should never be blanked, even without input: while any application is fullscreen, such as a game or a video player, or while a web browser plays a video. The browser rule can be limited to when the browser is in the foreground or fullscreen.";

	inline constexpr wchar_t HelpProcessControl[] =
		L"Keep the screen from being blanked while specific programs run, for example a movie player.\n\n"
		L"Add a program with a display name and its executable name. The executable name can contain wildcards (*) to match several programs: \"*player*.exe\" matches for example \"Microsoft.Media.Player.exe\", \"PotPlayerMini64.exe\" and \"KMPlayer64.exe\".\n\n"
		L"A program can also be required to be in the foreground, fullscreen, or keeping the display on, which most media players do while playing.\n\n"
		L"Universal Windows Platform (UWP) apps are not always detected correctly.";

	inline constexpr wchar_t HelpIgnoredKeys[] =
		L"Presses of these keys don't count as input: they don't restart the idle timer and don't wake a blanked screen.";

	inline constexpr wchar_t HelpRemoteStreaming[] =
		L"While this PC streams games or its desktop to another device, the TVs are turned off or their screens are blanked. Supported: Sunshine, Apollo, Vibepollo, NVIDIA GameStream (Moonlight), Steam Link and Remote Desktop (RDP).\n\n"
		L"The TVs stay off or blanked until the stream ends. With the TVs turned off, \"When a stream ends\" sets what happens then: turn them on, keep them off, or restore them to how they were when the stream started.\n\n"
		L"Sunshine, Apollo and Vibepollo are only detected when they are installed (not the portable version) and their log level is \"Info\" (the default) or more detailed.\n\n"
		L"You can also signal a stream yourself with the -streaming_connect and -streaming_disconnect commands, for example from commands that your streaming host runs before a stream starts and after it ends.";

	inline constexpr const wchar_t* CrtQuips[] = {
		L"Tube cooling down. Please wait.",
		L"Your OLED would never.",
		L"Old CRTs did this when the deflection coils shut down before the electron beam did.",
		L"No OLEDs were harmed in the making of this animation.",
		L"Careful, the screen is still warm.",
		L"Now showing in glorious 480i.",
		L"Signal lost. Snack break?",
		L"Remember to adjust the rabbit ears.",
		L"OLED pixels just switch off. No drama required.",
		L"Bzzzt... thunk." };

	inline constexpr wchar_t HelpTopology[] =
		L"With this option, each TV follows its display in Windows. When you disable the display (in the Windows display settings or the graphics card's control panel), the TV powers off; when you enable it again, the TV powers on. It is recommended on PCs with more than one display, and can be useful with a single display too.\n\n"
		L"Before you can turn it on, run the configuration guide, which matches each TV to its display.\n\n"
		L"Apply the display configuration at the sign-in screen: during startup, the TVs are powered according to the last known configuration, instead of after you sign in.\n\n"
		L"Requires a 2022 or later model (C2, G2 and later) with \"Always Ready\" turned on in the TV's settings.\n\n"
		L"Changing the graphics card or adding displays can make the matches invalid. If so, run the configuration guide again.";

	inline constexpr wchar_t HelpExternalApi[] =
		L"Scripts or other applications can use the \"External API\" to be notified of power events and to send commands to the devices. The usability of this is up to the creativity of the user, but can for example be used to trigger power state changes of non-LG devices, execute scripts, trigger RGB profiles etc. The functionality and implementation is currently in BETA and is preferrably discussed in the Discord #external-api channel.\n\n"
		L"The current implementation implements intra-process-communication via a named pipe and example scripts are available in the #external-api channel.";

	inline constexpr wchar_t Donate[] =
		L"This is free software, but your support is appreciated and there are donation pages set up over at PayPal and GitHub Sponsors.\n\n"
		L"Click 'PayPal' or 'GitHub Sponsors' to continue to that donation web page (a PayPal or GitHub account is required).\n\n"
		L"https://paypal.me/jpersson77\nhttps://github.com/sponsors/jpersson77";

	inline constexpr wchar_t ScanPrompt[] =
		L"Scanning will discover and add any LG devices found.\n\n"
		L"The scan is performed locally by filtering the 'Digital Media Devices' category in the device manager for LG devices.";

	inline constexpr wchar_t TestPrompt[] =
		L"You are about to test the ability to control this device.\n\n"
		L"Click Yes to power off the device. Then wait about 5 seconds, or until you hear an internal relay of the TV clicking, and click OK in the next dialog to power on the device again.";

	inline constexpr wchar_t RepairPrompt[] =
		L"Enabling this option will enforce re-pairing of all your devices.\n\nDo you want to enable this option?";
}
