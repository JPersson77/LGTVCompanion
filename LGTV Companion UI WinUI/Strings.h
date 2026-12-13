#pragma once

// Help texts shown by the "What's this?" links. They are the texts of the Win32 UI.
// Kept in one place so they can move to a shared file in Common\ that both UIs read.
namespace strings
{
	inline constexpr wchar_t HelpDevice[] =
		L"Name your devices so you can easily distinguish them.\n\n"
		L"The IP-address and MAC-address are the device's unique network identifiers. If the automatic scan did not determine the correct values please go into the network settings of your WebOS-device to check on the correct values.\n\n"
		L"Please note that both MAC address and IP are mandatory to set.";

	inline constexpr wchar_t HelpNetwork[] =
		L"Devices are powered on by means of wake-on lan (WOL) magic packets. The \"Automatic\" mode should work well on most systems, but depending on your network environment, device firmware and operating system you may need to choose one of the manual methods.\n\n"
		L"The manual method \"Device IP address\" sends unicast packets directly to the device IP, while the other two send to the network broadcast address or subnet broadcast address respectively.\n\n"
		L"Between the two broadcast options, the subnet approach is the most likely to work. The global network broadcast approach is prone to issues when multiple network interfaces are present (VPN, etc.), because the packet might be sent using the wrong interface.\n\n"
		L"The current subnet mask of the subnet(s) of your PC can be found by using the \"IPCONFIG /all\" command in the command prompt if it is not correctly detected automatically.\n\n"
		L"If needed, it is also possible to manually specify the Network Adapter to use for sending Wake-On-Lan packets";

	inline constexpr wchar_t HelpConnection[] =
		L"The Firmware option should be set to \"Default\" for all newer devices which expect a secure connection using SSL/TLS. The \"Legacy\" option ensures compatibility with older devices or devices with a firmware version from 2022 or older.\n\n"
		L"The Persistence option determines whether the connection will remain active/connected from the device is powered on until it is powered off, for automatically managed devices. Otherwise the connection is disconnected immediately after each work. Persistent connections will generally offer improved response times over non-persistent connections, but if your network is intermittently unavailable, for example due to using a laptop with disconnected modern standby or due to general network stability it is recommended to disable persistent connections. The Keep Alive option adds recurring ping-pong packets to the persistent connections which may help the app with determining network and device availability.\n\n"
		L"The default option \"Off\" should work well for most systems, but it is recommended to set the option according to usage and what fits your system.";

	inline constexpr wchar_t HelpSourceInput[] =
		L"Please select the source input of the PC, i.e. the HDMI-input that the PC is connected to.\n\n"
		L"The option to prevent powering off the device during non-PC use will ensure that the device is not accidentally powered off or that the screen is turned off while you are using the device for watching other things, i.e. when you are busy watching Netflix or gaming on your console.\n\n"
		L"The setting to switch to the HDMI input the PC is connected to when powering on can be used with a configurable delay to ensure that the HDMI input of the PC is switched to timely.";

	inline constexpr wchar_t HelpShutdownTiming[] =
		L"The timing option determine the timing when managing system shutdown or restart. Depending on specifics of your system you may need to change this option.\n\n"
		L"When set to \"Default\" the app will trigger the shutdown/restart routine as late as possible during system shutdown which for most systems will work fine. The \"Early\" method will trigger the shutdown/restart routine a bit earlier, which will consequently leave more time during shutdown for communicating with the devices, but with an increased risk of not properly detecting restarts. On the other hand, if the system has issues with detecting restarts properly then please consider changing to \"Delayed\" which will add a slight delay to the shutdown, thus allowing more time for the system to properly communicate with the app.";

	inline constexpr wchar_t HelpRestartStringsAutomatic[] =
		L"It is not necessary to manually configure localised restart strings on this system, as the application can automatically determine whether a reboot or shutdown has been initiated on this system.";

	inline constexpr wchar_t HelpRestartStringsManual[] =
		L"This application depend on localised events in the windows event log to determine whether a reboot or shutdown was initiated by the user.\n\n"
		L"It seems the OS on this system is localised in a language not yet managed by the application and the user must therefore assist with manually indicating which word or phrase that refers to the system restarting.\n\n"
		L"Please put a checkmark for every word or phrase that refers to 'restart' in the list and make sure that the other checkboxes in the list are unchecked.\n\n"
		L"Do you want to contribute to automatic detection of this language in a future release? Please press \"Yes\" to open a google sheet where you can submit your input.";
	// The same text for the (i) popup, which has a link instead of a Yes button
	inline constexpr wchar_t HelpRestartStringsManualFlyout[] =
		L"This application depend on localised events in the windows event log to determine whether a reboot or shutdown was initiated by the user.\n\n"
		L"It seems the OS on this system is localised in a language not yet managed by the application and the user must therefore assist with manually indicating which word or phrase that refers to the system restarting.\n\n"
		L"Please put a checkmark for every word or phrase that refers to 'restart' in the list and make sure that the other checkboxes in the list are unchecked.\n\n"
		L"Do you want to contribute to automatic detection of this language in a future release? Use the link below to open a google sheet where you can submit your input.";

	// The same words as the Win32 UI, in the two parts of the General page
	inline constexpr wchar_t HelpPowerOn[] =
		L"The power on timeout sets the maximum number of seconds the app will attempt to power on devices. Please consider increasing this value if your PC needs more time to establish contact with the WebOS-devices during system boot.";
	inline constexpr wchar_t HelpUpdates[] =
		L"The option to automatically notify of-, or silently install, new versions of the application ensure that LGTV Companion is up-to-date.";

	inline constexpr wchar_t HelpLogging[] =
		L"The option to enable logging is very useful for troubleshooting issues. If you are experiencing issues with the operations of this app please configure the log level to \"Debug\" to properly capture any issues.";

	inline constexpr wchar_t HelpUserIdle[] =
		L"The user idle mode will automatically blank the screen, i e turn the transmitters off, in the absence of user input from keyboard, mouse and/or controllers. The difference, when compared to both the screensaver and windows power plan settings, is that those OS implemented power saving features utilize more obscured variables for determining user idle / busy states, and which can also be programmatically overridden f.e. by games, media players, production software or your web browser, In short, and simplified, this option is a more aggressively configured screen and power saver.\n\n"
		L"Please configure the time, in minutes, without user input from keyboard, mouse or game controllers before User Idle Mode is triggered and the screen is blanked.\n\n"
		L"Screen blanking can be globally disabled for fullscreen applications and for web-browsers while a video or a game is playing.\n\n"
		L"Specify if the TV's speakers should be muted when User Idle Mode is triggered.\n\n"
		L"Consider disabling the fallback input detection if you are experiencing an issue where User Idle Mode does not trigger properly. The fallback method is however required when working with some virtual or remote desktops.";

	inline constexpr wchar_t HelpProcessControl[] =
		L"Enable detailed process control to set rules and conditions for a specific process. E.g. to prevent the screen blanking while running a specific movie player.\n\n"
		L"Please type display name and name of the executable for the process which should prevent Screen Blanking. The name of the executable can contain wildcard characters (*) to match multiple processes.\n\n"
		L"It is for example possible to set the executable name to \"*player*.exe\" to match multiple media players, e.g. \"Microsoft.Media.Player.exe\", \"PotPlayerMini64.exe\" and \"KMPlayer64.exe\"\n\n"
		L"Please note that Universal Windows Platform (UWP) apps are not always detected correctly.";

	inline constexpr wchar_t HelpIgnoredKeys[] =
		L"Specify keys that are ignored when determining idle state. This is used to keep User Idle Mode active even though the specified keys are pressed.";

	inline constexpr wchar_t HelpRemoteStreaming[] =
		L"The option to support remote streaming hosts will power off or blank the screen of managed devices while the system is acting as streaming host or being remoted into. Supported hosts include Nvidia gamestream, Moonlight, Sunshine, Apollo, Steam Link and RDP.\n\n"
		L"Please note that the devices will remain powered off / blanked until the remote connection is disconnected.\n\n"
		L"NOTE! Support for detecting Sunshine/Apollo require Sunshine/Apollo to be installed (i.e. not portable) and Sunshine/Apollo logging level be at minimum on level \"Info\" (default)\n\n"
		L"NOTE! The user can manually force LGTV Companion to detect a connection or disconnect with CLI-commands: -streaming_connect and -streaming_disconnect. This can for example be used with most streaming hosts' command buffers that are performed before streaming and after streaming stopped.";

	inline constexpr wchar_t HelpTopology[] =
		L"The option to support the windows multi-monitor topology ensures that the power state of individual devices will match the enabled or disabled state in the Windows monitor configuration, i e when an HDMI-output is disabled in the graphics card configuration the associated device will also power off. If you have a multi-monitor system and a compatible WebOS device it is recommended to configure and enable this feature. It may also be beneficial to enable the feature even for single-monitor systems.\n\n"
		L"The option to restore the topology configuration at logon screen will apply the last known configuration immediately at the logon screen during system boot, instead of after the user logged in.\n\n"
		L"PLEASE NOTE! Support for the monitor topology option is limited to models with the \"Always Ready\" feature, i.e. 2022 models C2, G2 etc and onwards.\n\n"
		L"\"Always Ready\" must be enabled in the settings of a compatible WebOS device to ensure that the feature works properly.\n\n"
		L"ALSO NOTE! A change of GPU or addition of more displays may invalidate the configuration. If so, please run the configuration guide again to ensure correct operation.";

	inline constexpr wchar_t HelpExternalApi[] =
		L"Scripts or other applications can use the \"External API\" to be notified of power events and to send commands to the devices. The usability of this is up to the creativity of the user, but can for example be used to trigger power state changes of non-LG devices, execute scripts, trigger RGB profiles etc. The functionality and implementation is currently in BETA and is preferrably discussed in the Discord #external-api channel.\n\n"
		L"The current implementation implements intra-process-communication via a named pipe and example scripts are available in the #external-api channel.";

	inline constexpr wchar_t Donate[] =
		L"This is free software, but your support is appreciated and there is a donation page set up over at PayPal.\n\n"
		L"Click 'Yes' to continue to the PayPal donation web page (a PayPal account is required for this link).\n\nhttps://paypal.me/jpersson77";

	inline constexpr wchar_t ScanPrompt[] =
		L"Scanning will discover and add any LG devices found.\n\n"
		L"The scan is performed locally by filtering the 'Digital Media Devices' category in the device manager for LG devices.";

	inline constexpr wchar_t TestPrompt[] =
		L"You are about to test the ability to control this device.\n\n"
		L"Click Yes to power off the device. Then wait about 5 seconds, or until you hear an internal relay of the TV clicking, and click OK in the next dialog to power on the device again.";

	inline constexpr wchar_t RepairPrompt[] =
		L"Enabling this option will enforce re-pairing of all your devices.\n\nDo you want to enable this option?";
}
