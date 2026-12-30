#define WIN32_LEAN_AND_MEAN
#define WINVER 0x0A00
#define _WIN32_WINNT 0x0A00
#define _WINSOCK_DEPRECATED_NO_WARNINGS

#if defined _M_IX86
#pragma comment(linker,"/manifestdependency:\"type='win32' name='Microsoft.Windows.Common-Controls' version='6.0.0.0' processorArchitecture='x86' publicKeyToken='6595b64144ccf1df' language='*'\"")
#elif defined _M_IA64
#pragma comment(linker,"/manifestdependency:\"type='win32' name='Microsoft.Windows.Common-Controls' version='6.0.0.0' processorArchitecture='ia64' publicKeyToken='6595b64144ccf1df' language='*'\"")
#elif defined _M_X64
#pragma comment(linker,"/manifestdependency:\"type='win32' name='Microsoft.Windows.Common-Controls' version='6.0.0.0' processorArchitecture='amd64' publicKeyToken='6595b64144ccf1df' language='*'\"")
#elif defined _M_ARM64
#pragma comment(linker,"/manifestdependency:\"type='win32' name='Microsoft.Windows.Common-Controls' version='6.0.0.0' processorArchitecture='arm64' publicKeyToken='6595b64144ccf1df' language='*'\"")
#else
#pragma comment(linker,"/manifestdependency:\"type='win32' name='Microsoft.Windows.Common-Controls' version='6.0.0.0' processorArchitecture='*' publicKeyToken='6595b64144ccf1df' language='*'\"")
#endif

#include "daemon.h"
#include "../Common/common_app_define.h"
#include "../Common/ipc_v2.h"
#include "../Common/preferences.h"
#include "../Common/tools.h"
#include "../Common/window_theme.h"
#include <stdlib.h>
#include <fstream>
#include <thread>
#include <shellapi.h>
#include <urlmon.h>
#include <wtsapi32.h>
#include <tlhelp32.h>
#include <tchar.h>
#include <hidusage.h>
#include <initguid.h>
#include <devpkey.h>
#include <usbiodef.h>
#include <Dbt.h>
#include <Hidsdi.h>
#include <hidpi.h>
#include <algorithm>
#include <Shobjidl.h>
#include <ctime>
#include <boost/date_time/posix_time/posix_time.hpp>
#include "user_idle_mode.h"
#include "resource.h"

#pragma comment(lib, "urlmon.lib")
#pragma comment(lib, "Wtsapi32.lib")
#pragma comment(lib, "hid.lib")
#pragma comment(lib, "Shell32.lib")
#pragma comment(lib, "ntdll.lib")
#pragma comment(lib, "Cfgmgr32.lib")

#define			APPNAME_SHORT							L"LGTVdaemon"
#define			APPNAME_FULL							L"LGTV Companion Daemon"
#define         TIMER_MAIN								18
#define         TIMER_IDLE								19
#define         TIMER_TOPOLOGY							20
#define         TIMER_CHECK_PROCESSES					21
#define         TIMER_TOPOLOGY_COLLECTION				22
#define         TIMER_VERSIONCHECK						23
#define			TIMER_REMOTE_CONNECT					24
#define			TIMER_REMOTE_DISCONNECT					25
#define			TIMER_REMOTE_DISCONNECT2				26
#define         TIMER_MAIN_DELAY_WHEN_BUSY				1000
#define         TIMER_MAIN_DELAY_WHEN_IDLE				500
#define         TIMER_MAIN_DELAY_FALLBACK_CHECK			50		// used while idle, when GetLastInputInfo() needs to be sampled closely
#define         TIMER_REMOTE_DELAY						3000
#define         TIMER_TOPOLOGY_DELAY					8000
#define         TIMER_VERSIONCHECK_DELAY				30000
#define         TIMER_CHECK_PROCESSES_DELAY				5000
#define         TIMER_TOPOLOGY_COLLECTION_DELAY			3000
#define			COPYDATA_MUTEX_WAIT						10
#define         APP_DISPLAYCHANGE						WM_USER+10
#define         APP_SET_MESSAGEFILTER					WM_USER+11
#define         APP_USER_IDLE_ON						1
#define         APP_USER_IDLE_OFF						2
#define         TOPOLOGY_OK								1
#define         TOPOLOGY_ERROR							2
#define         TOPOLOGY_UNDETERMINED					3
#define         TOPOLOGY_OK_DISABLE						4
#define			HSHELL_UNDOCUMENTED_FULLSCREEN_EXIT		0x36
#define			REMOTE_STEAM_CONNECTED					0x0001
#define			REMOTE_STEAM_NOT_CONNECTED				0x0002
#define			REMOTE_NVIDIA_CONNECTED					0x0004
#define			REMOTE_NVIDIA_NOT_CONNECTED				0x0008
#define			REMOTE_RDP_CONNECTED					0x0010
#define			REMOTE_RDP_NOT_CONNECTED				0x0020
#define			REMOTE_SUNSHINE_CONNECTED				0x0040
#define			REMOTE_SUNSHINE_NOT_CONNECTED			0x0080
#define			REMOTE_APOLLO_CONNECTED					0x0100
#define			REMOTE_APOLLO_NOT_CONNECTED				0x0200
#define			REMOTE_VIBEPOLLO_CONNECTED				0x0400
#define			REMOTE_VIBEPOLLO_NOT_CONNECTED			0x0800
#define			SUNSHINE_FILE_CONF						"sunshine.conf"
#define			SUNSHINE_FILE_LOG						"sunshine.log"
#define			SUNSHINE_FILE_SVC						L"sunshine.exe"
#define			SUNSHINE_DIR_LOGS						"logs"
#define			SUNSHINE_INDEX_APOLLO					1
#define			SUNSHINE_INDEX_VIBEPOLLO				2
#define			HID_VENDOR_ID_VALVE						0x28DE
// Steam Controller 2 products, per SDL's usb_ids.h
#define			HID_PRODUCT_ID_TRITON					0x1302	// wired
#define			HID_PRODUCT_ID_TRITON_BLE				0x1303
#define			HID_PRODUCT_ID_PUCK						0x1304
#define			HID_PRODUCT_ID_NEREID					0x1305	// another dongle
#define			HID_VALVE_USAGE_PUCK_CONTACTS			0x0002	// charging contacts of the Puck, not a controller
// Steam Controller 2 ("Triton") vendor HID input report IDs, per SDL's steam/controller_structs.h
#define			HID_VALVE_TRITON_STATE					0x42
#define			HID_VALVE_TRITON_STATE_BLE				0x45
#define			HID_VALVE_TRITON_STATE_TIMESTAMP		0x47

#define			UNKNOWN_REPORTS_LOG_DELAY				(10 * 1000)
#define			HID_USAGE_PAGE_VENDOR_FIRST				0xFF00
#define			CONTROLLER_ACTIVE_LOG_INTERVAL			(10 * 60 * 1000)


struct DisplayInfo {					// Display info
	DISPLAYCONFIG_TARGET_DEVICE_NAME	target;
	HMONITOR							hMonitor;
	HDC									hdcMonitor;
	RECT								rcMonitor2;
	MONITORINFOEX						monitorinfo;
};
struct RemoteWrapper {					// Remote streaming info
	bool								bRemoteCurrentStatusNvidia = false;
	bool								bRemoteCurrentStatusSteam = false;
	bool								bRemoteCurrentStatusRDP = false;
	bool								bRemoteCurrentStatusSunshine = false;
	bool								bRemoteCurrentStatusApollo = false;
	bool								bRemoteCurrentStatusVibepollo = false;
	std::wstring						sCurrentlyRunningWhitelistedProcess = L"";
	std::wstring						sCurrentlyRunningFsExcludedProcess = L"";
	std::vector<std::string>			Sunshine_Log_Files;		// configured log file, per entry in sunshine_list
	std::vector<std::string>			Sunshine_Log_Active;	// log file currently being written to
	std::vector<uintmax_t>				Sunshine_Log_Sizes;

	struct SunshineHost {
		std::string						registry_key;
		std::string						registry_value;	
	};
	const std::vector<SunshineHost>		sunshine_list{
	{ "SOFTWARE\\LizardByte\\Sunshine", "" },	//sunshine reg location
	{ "SOFTWARE\\SudoMaker\\Apollo", "" },		//apollo reg location
	{ "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\Vibepollo", "InstallLocation" }	//vibepollo reg location
	};
	const std::vector<std::wstring>		stream_proc_list{
	L"steam_monitor.exe"				//steam server
	};
	const std::vector<std::wstring>		stream_usb_list_gamestream{
	L"usb#vid_0955&pid_b4f0"			//nvidia
	};
} Remote;

struct ControllerInfo { // Cache for raw input data stuff
	std::wstring device_path;
	bool ignored = false; // vendor-defined collection which is not suported
	std::vector<BYTE>				preparsed_data; // empty if not available
	std::vector<HIDP_BUTTON_CAPS>	button_caps;
	std::vector<HIDP_VALUE_CAPS>	value_caps;
	std::vector<USAGE>				usages; // buffer for the pressed buttons, sized for button_caps[0]
	std::vector<int>				axis_value; // same size as value_caps
	std::array<BYTE, 32>			last_report = { 0 }; // vendor defined path only, holds the longest relevant part of a state report
	std::set<BYTE>					unknown_report_ids; // vendor-defined path only
	DWORD							last_report_size = 0;
	BYTE							last_report_id = 0;
	DWORD							vendor_id = 0;
	DWORD							product_id = 0;
	USHORT							usage_page = 0;
	USHORT							usage = 0;
	std::wstring					name; // for the log
	DWORD							unknown_reports_since = 0;
	bool							unknown_reports_logged = false;
	bool							state_report_seen = false;

	// Always derived from the buffer of this very object, so that the struct can be copied safely
	PHIDP_PREPARSED_DATA ppd() { return preparsed_data.empty() ? NULL : reinterpret_cast<PHIDP_PREPARSED_DATA>(preparsed_data.data()); }
	bool isValveVendorCollection() const { return vendor_id == HID_VENDOR_ID_VALVE && usage_page >= HID_USAGE_PAGE_VENDOR_FIRST; }
};

// Globals:
namespace globals
{
	HINSTANCE										h_instance;  // current instance
	HWND											h_main_wnd = NULL;
	bool											user_is_idle = false;
	bool											daemon_is_visible = true;
	HANDLE											h_pipe = INVALID_HANDLE_VALUE;
	UINT											custom_shellhook_message;
	UINT											custom_daemon_restart_message;
	UINT											custom_daemon_close_message;
	UINT											custom_daemon_idle_message;
	UINT											custom_daemon_unidle_message;
	UINT											custom_updater_close_message;
	UINT											manual_user_idle_mode = 0;
	HBRUSH											h_backbrush;
	window_theme::Theme								theme;
	std::vector<RECT>								cards;      // the rounded cards drawn behind the text boxes
	time_t											time_of_last_topology_change = 0;
	DWORD											time_of_last_raw_input = 0;
	DWORD											time_of_last_mouse_sample = 0;
	DWORD											time_of_last_input_info = 0;
	time_t											time_of_last_version_check = 0;
	DWORD											last_input = 0;
	DWORD											timer_main_delay = TIMER_MAIN_DELAY_WHEN_BUSY; // current interval of TIMER_MAIN
	DWORD											time_of_last_controller_tick = 0;
	int												number_of_mouse_checks = 0;
	bool											last_keyboard_input_was_ignored = false;
	bool											windows_power_status_on = false;
	bool											windows_power_status_on_when_remote_connect = false;
	inline static std::mutex						copydata_mutex_;

	std::shared_ptr<IpcClient2>						p_pipe_client;
	Preferences										Prefs(CONFIG_FILE);
	std::string										session_id;
	std::unordered_map<HANDLE, ControllerInfo>		g_device_cache;				// Key = raw input device handle, only valid while the device is connected
	std::unordered_set<std::wstring>				g_logged_devices;			// Device paths already logged, with a prefix for some messages. Not cleared with the cache, to avoid log spam
	std::unordered_map<DWORD, DWORD>				g_controller_active_logged; // Key = VID/PID, value = tick of the last "keeping the user active" log
	std::wstring									last_activity_source;		// for the log only
}

//Application entry point
int APIENTRY wWinMain(_In_ HINSTANCE Instance,
	_In_opt_ HINSTANCE hPrevInstance,
	_In_ LPWSTR    lpCmdLine,
	_In_ int       nCmdShow)
{
	UNREFERENCED_PARAMETER(hPrevInstance);
	UNREFERENCED_PARAMETER(nCmdShow);
	MSG msg;
	HPOWERNOTIFY					rsrn;
	HPOWERNOTIFY					rpsn;
	HDEVNOTIFY						dev_notify = NULL;
	std::wstring window_title;
	globals::h_instance = Instance;

	//commandline processing
	if (lpCmdLine)
	{
		std::wstring CommandLineParameters = lpCmdLine;
		transform(CommandLineParameters.begin(), CommandLineParameters.end(), CommandLineParameters.begin(), ::tolower);

		if (CommandLineParameters == L"-run_hidden") // launched from task scheduler as hidden
			globals::daemon_is_visible = false;
		else if (CommandLineParameters == L"-run_visible") // launched from task scheduler as visible
			globals::daemon_is_visible = true;
		else if (CommandLineParameters == L"-restart") // launched from UI when applying configuration
		{
			if (!tools::startScheduledTask(TASK_FOLDER, TASK_DAEMON))
				MessageBox(NULL, L"Failed to launch the Daemon. The Microsoft Task Scheduler service may be stopped", L"Error", MB_OK | MB_ICONEXCLAMATION);
			return 0;
		}
		else // launched by user
		{
			globals::daemon_is_visible = true;
		}
	}
	else 
	{
		globals::daemon_is_visible = true;
	}
	globals::custom_shellhook_message = RegisterWindowMessage(L"SHELLHOOK");
	globals::custom_daemon_restart_message = RegisterWindowMessage(CUSTOM_MESSAGE_RESTART);
	globals::custom_daemon_close_message = RegisterWindowMessage(CUSTOM_MESSAGE_CLOSE);
	globals::custom_daemon_idle_message = RegisterWindowMessage(CUSTOM_MESSAGE_IDLE);
	globals::custom_daemon_unidle_message = RegisterWindowMessage(CUSTOM_MESSAGE_UNIDLE);
	globals::custom_updater_close_message = RegisterWindowMessage(CUSTOM_MESSAGE_UPD_CLOSE);

	// if the app is already running as another process, tell the other process(es) to exit
	closeExistingProcess();

	// Initiate PipeClient IPC
	globals::p_pipe_client = std::make_shared<IpcClient2>(PIPENAME, ipcCallback, (LPVOID)NULL);

	// read the configuration file and init prefs
	if(!globals::Prefs.isInitialised())
	{
		communicateWithService(L"errorconfig", false);
		return false;
	}

	// Get Session ID
	PULONG pSessionId = NULL;
	DWORD BytesReturned = 0;
	if (WTSQuerySessionInformationA(WTS_CURRENT_SERVER_HANDLE, WTS_CURRENT_SESSION, WTSSessionId, (LPSTR*)&pSessionId, &BytesReturned))
	{
		DWORD id = (DWORD)*pSessionId;
		WTSFreeMemory(pSessionId);
		globals::session_id = std::to_string(id);
	}

	// create main window (dialog)
	globals::theme = window_theme::create();	// follows the light or dark app theme of Windows
	globals::h_backbrush = globals::theme.brush;
	HICON h_icon = LoadIcon(globals::h_instance, MAKEINTRESOURCE(IDI_ICON1));
	window_title = APPNAME_FULL;
	window_title += L" v";
	window_title += APP_VERSION;
	globals::h_main_wnd = CreateDialog(globals::h_instance, MAKEINTRESOURCE(IDD_MAIN), NULL, (DLGPROC)WndProc);
	SetWindowText(globals::h_main_wnd, window_title.c_str());
	SendMessage(globals::h_main_wnd, WM_SETICON, ICON_BIG, (LPARAM)h_icon);

	//allow WM_COPYDATA to elevated
	CHANGEFILTERSTRUCT cfs = { sizeof(cfs), 0 }; 
	ChangeWindowMessageFilterEx(globals::h_main_wnd, WM_COPYDATA, MSGFLT_ALLOW, &cfs);

	// start timers
	if (globals::Prefs.updater_mode_ != PREFS_UPDATER_OFF)
		SetTimer(globals::h_main_wnd, TIMER_VERSIONCHECK, TIMER_VERSIONCHECK_DELAY, (TIMERPROC)NULL);
	if (globals::Prefs.topology_support_)
		SetTimer(globals::h_main_wnd, TIMER_TOPOLOGY, TIMER_TOPOLOGY_DELAY, (TIMERPROC)NULL);
	if (globals::Prefs.remote_streaming_host_support_)
		SetTimer(globals::h_main_wnd, TIMER_CHECK_PROCESSES, TIMER_CHECK_PROCESSES_DELAY, (TIMERPROC)NULL);
	if (globals::Prefs.user_idle_mode_)
	{
		rawInput_RegisterDevices(globals::h_main_wnd);
		globals::time_of_last_raw_input = GetTickCount();
		setMainTimer(TIMER_MAIN_DELAY_WHEN_BUSY);
		SetTimer(globals::h_main_wnd, TIMER_IDLE, globals::Prefs.user_idle_mode_delay_ * 60 * 1000, (TIMERPROC)NULL);
	}

	// log some basic info
	std::wstring log_message;
	log_message = window_title;
	log_message += L" is running.";
	log(log_message);
	communicateWithService(L"started", false);
	log_message = L"Session ID is: ";
	log_message += tools::widen(globals::session_id);
	log(log_message);

	// register to receive power notifications
	rsrn = RegisterSuspendResumeNotification(globals::h_main_wnd, DEVICE_NOTIFY_WINDOW_HANDLE);
	rpsn = RegisterPowerSettingNotification(globals::h_main_wnd, &(GUID_CONSOLE_DISPLAY_STATE), DEVICE_NOTIFY_WINDOW_HANDLE);

	// register to receive device attached/detached messages
	DEV_BROADCAST_DEVICEINTERFACE NotificationFilter;
	if (globals::Prefs.remote_streaming_host_support_)
	{
		ZeroMemory(&NotificationFilter, sizeof(NotificationFilter));
		NotificationFilter.dbcc_size = sizeof(DEV_BROADCAST_DEVICEINTERFACE);
		NotificationFilter.dbcc_devicetype = DBT_DEVTYP_DEVICEINTERFACE;
		memcpy(&(NotificationFilter.dbcc_classguid), &(GUID_DEVINTERFACE_USB_DEVICE), sizeof(struct _GUID));
		dev_notify = RegisterDeviceNotification(globals::h_main_wnd, &NotificationFilter, DEVICE_NOTIFY_WINDOW_HANDLE);

		WTSRegisterSessionNotification(globals::h_main_wnd, NOTIFY_FOR_ALL_SESSIONS);

		Remote.Sunshine_Log_Files = sunshine_GetLogFiles();
		for (auto& configured : Remote.Sunshine_Log_Files)
		{
			std::string active = sunshine_GetActiveLogFile(configured);
			Remote.Sunshine_Log_Active.push_back(active);
			try
			{
				Remote.Sunshine_Log_Sizes.push_back(active != "" ? std::filesystem::file_size(std::filesystem::path(active)) : 0);
			}
			catch (...)
			{
				Remote.Sunshine_Log_Sizes.push_back(0);
			}
		}
	}


	// message loop:
	while (GetMessage(&msg, NULL, 0, 0))
	{
		if (!IsDialogMessage(globals::h_main_wnd, &msg))
		{
			TranslateMessage(&msg);
			DispatchMessage(&msg);
		}
	}

	//clean up
	globals::p_pipe_client->terminate();
	window_theme::destroy(globals::theme);
	UnregisterSuspendResumeNotification(rsrn);
	UnregisterPowerSettingNotification(rpsn);
	if (dev_notify)
		UnregisterDeviceNotification(dev_notify);
	if (globals::Prefs.remote_streaming_host_support_)
		WTSUnRegisterSessionNotification(globals::h_main_wnd);
	rawInput_ClearCache();
	return (int)msg.wParam;
}

//   Process messages for the main window.
LRESULT CALLBACK WndProc(HWND hWnd, UINT message, WPARAM wParam, LPARAM lParam)
{
	// handle intra-app custom messages
	if (message == globals::custom_daemon_close_message)
		PostMessage(hWnd, WM_CLOSE, NULL, NULL);
	else if (message == globals::custom_daemon_restart_message)
	{
		tools::startScheduledTask(TASK_FOLDER, TASK_DAEMON);
		PostMessage(hWnd, WM_CLOSE, NULL, NULL);
	}
	else if (message == globals::custom_daemon_idle_message)
	{
		if (globals::Prefs.user_idle_mode_)
		{
			globals::manual_user_idle_mode = APP_USER_IDLE_ON;
			globals::user_is_idle = true;
			setMainTimer(TIMER_MAIN_DELAY_FALLBACK_CHECK);
			SetTimer(hWnd, TIMER_IDLE, globals::Prefs.user_idle_mode_delay_ * 60 * 1000, (TIMERPROC)NULL);
			log(L"User forced user idle mode!");
			communicateWithService(L"useridle", false);
		}
		else
			log(L"Can not force user idle mode, as the feature is not enabled in the global options!");
	}
	else if (message == globals::custom_daemon_unidle_message)
	{
		if (globals::Prefs.user_idle_mode_)
		{
			globals::manual_user_idle_mode = 0;
			globals::user_is_idle = false;
			setMainTimer(TIMER_MAIN_DELAY_WHEN_BUSY);
			SetTimer(hWnd, TIMER_IDLE, globals::Prefs.user_idle_mode_delay_ * 60 * 1000, (TIMERPROC)NULL);
			globals::time_of_last_raw_input = GetTickCount();
			log(L"User forced unsetting user idle mode!");
			communicateWithService(L"userbusy", false);
		}
		else
			log(L"Can not force unset user idle mode, as the feature is not enabled in the global options!");
	}

	switch (message)
	{
	case WM_INITDIALOG:
	{
		SetCurrentProcessExplicitAppUserModelID(L"JPersson.LGTVCompanion.18");
		window_theme::apply(hWnd, globals::theme);
		SetWindowPos(hWnd, NULL, 0, 0, 480, 300, SWP_NOMOVE );
		PostMessage(hWnd, APP_SET_MESSAGEFILTER, NULL, NULL);

	}break;
	case APP_SET_MESSAGEFILTER:
	{
		ChangeWindowMessageFilterEx(hWnd, globals::custom_daemon_restart_message, MSGFLT_ALLOW, NULL);
		ChangeWindowMessageFilterEx(hWnd, globals::custom_daemon_idle_message, MSGFLT_ALLOW, NULL);
		ChangeWindowMessageFilterEx(hWnd, globals::custom_daemon_unidle_message, MSGFLT_ALLOW, NULL);
		ChangeWindowMessageFilterEx(hWnd, globals::custom_daemon_close_message, MSGFLT_ALLOW, NULL);
		if (globals::daemon_is_visible)
			SetWindowPos(hWnd, HWND_TOP, 0, 0, 481, 301, SWP_NOMOVE);
			ShowWindow(globals::h_main_wnd, globals::daemon_is_visible ? SW_SHOWNORMAL : SW_HIDE);
	}break;

	case WM_INPUT:
	{
		if (!lParam)
			return 0;
		DWORD tick_now = GetTickCount();

		// skip if user activity was already detected within previous 1000ms
		if ((tick_now - globals::time_of_last_raw_input) < TIMER_MAIN_DELAY_WHEN_BUSY)
		{
			return 0;
		}

		//get raw input into buffer
		HRAWINPUT h_raw_input = reinterpret_cast<HRAWINPUT>(lParam);
		UINT size = 0;
		if (GetRawInputData(h_raw_input, RID_INPUT, nullptr, &size, sizeof(RAWINPUTHEADER)) == -1)
			return 0;
		if (size == 0)
			return 0;
		static std::vector<BYTE> buffer; 
		if (buffer.size() < size)
			buffer.resize(size);
		if (GetRawInputData(h_raw_input, RID_INPUT, buffer.data(), &size, sizeof(RAWINPUTHEADER)) != size) 
			return 0;
		PRAWINPUT raw = reinterpret_cast<PRAWINPUT>(buffer.data());

		// Was a key pressed?
		if (raw->header.dwType == RIM_TYPEKEYBOARD)
		{
			if (globals::Prefs.user_idle_mode_ignored_keys_)
			{
				DWORD key_code = tools::keyCodeFromRawKeyboard(raw->data.keyboard);
				if (std::find(globals::Prefs.ignored_keys.begin(), globals::Prefs.ignored_keys.end(), key_code) != globals::Prefs.ignored_keys.end())
				{
					globals::last_keyboard_input_was_ignored = true;
					return 0;
				}
			}
			recordActivity(tick_now, L"keyboard");
			return 0;
		}
		// Was the mouse moved?
		else if (raw->header.dwType == RIM_TYPEMOUSE)
		{
			// avoid accidental mouse-wake
			if (tick_now - globals::time_of_last_mouse_sample < 25)
				break;
			if (tick_now - globals::time_of_last_mouse_sample > 500)
				globals::number_of_mouse_checks = 1;
			else
				globals::number_of_mouse_checks++;
			if (globals::number_of_mouse_checks >= 3)
				recordActivity(tick_now, L"mouse");
			globals::time_of_last_mouse_sample = tick_now;
			return 0;
		}
		// If not mouse or keyboard, then a controller was used
		else
		{
			if (raw->header.hDevice == NULL) // injected input
				return 0;
			// Check if controller exists in cache or perform initialization
			auto it = globals::g_device_cache.find(raw->header.hDevice);
			if (it == globals::g_device_cache.end()) {
				const std::wstring devicePath = rawInput_GetDevicePath(raw->header.hDevice);
				if (devicePath.empty() || !rawInput_AddToCache(devicePath, raw->header.hDevice))
					return 0;
				it = globals::g_device_cache.find(raw->header.hDevice); // Re-check after insertion attempt
				if (it == globals::g_device_cache.end())
					return 0;
			}
			ControllerInfo& cache = it->second;
			if (cache.ignored)
				return 0;

			// Valve path
			// Valve vendor-defined collections (Steam Controller 2) expose opaque data which
			// cannot be interpreted via the generic button/axis path (below). They stream
			// continuously (sequence number, gyro/accelerometer), so only the user-actuated
			// fields of the known state reports may count as activity.
			if (cache.isValveVendorCollection())
			{
				std::wstring trigger;
				if (rawInput_ValveVendorReportIsUserActivity(cache, raw->data.hid, trigger))
					rawInput_SetControllerActivity(cache, tick_now, trigger);
				rawInput_LogUnknownValveReports(cache, raw->data.hid.dwSizeHid, tick_now);
				return 0;
			}

			// Generic path below (XBOX, PS5, ...)
			// Check whether a digital button was pressed on the controller
			if (!cache.usages.empty())
			{
				ULONG usageLength = (ULONG)cache.usages.size();
				if (HidP_GetUsages(HidP_Input, cache.button_caps[0].UsagePage, 0, cache.usages.data(), &usageLength, cache.ppd(),
					reinterpret_cast<PCHAR>(raw->data.hid.bRawData), raw->data.hid.dwSizeHid) == HIDP_STATUS_SUCCESS
					&& usageLength > 0)
				{
					rawInput_SetControllerActivity(cache, tick_now, L"button " + std::to_wstring(cache.usages[0]) + L" pressed");
					return 0;
				}
			}
			// avoid accidental wake (sticks)
			if (tick_now - globals::time_of_last_controller_tick < 5)
			{
				return 0;
			}
			globals::time_of_last_controller_tick = tick_now;
			std::wstring trigger; // the first axis that was moved
			for (size_t i = 0; i < cache.value_caps.size(); ++i)
			{
				//ps5-fix
				if (i == 6 || i == 8)
					continue;
				const HIDP_VALUE_CAPS& valueCaps = cache.value_caps[i];
				ULONG value;
				if (HidP_GetUsageValue(HidP_Input, valueCaps.UsagePage, 0, valueCaps.Range.UsageMin, &value, cache.ppd(),
					reinterpret_cast<PCHAR>(raw->data.hid.bRawData), raw->data.hid.dwSizeHid) == HIDP_STATUS_SUCCESS)
				{
					// Scale to normalized range
					int scaledValue = value;
					if (valueCaps.LogicalMin < valueCaps.LogicalMax)
					{
						LONG min = valueCaps.LogicalMin;
						LONG max = valueCaps.LogicalMax;
						scaledValue = (int)((value - min) * 65535 / (max - min));
					}
					// check if sticks were moved
					if (cache.axis_value[i] != -1)
					{
						const int change = abs(cache.axis_value[i] - scaledValue);
						if (change >= (int)(0.045 * 65535) && trigger.empty()) // sensitivity of the input detection
							trigger = rawInput_FormatAxisRelativeChange(L"axis " + std::to_wstring(i), change);
					}
					cache.axis_value[i] = scaledValue;
				}
			}
			if (!trigger.empty())
				rawInput_SetControllerActivity(cache, tick_now, trigger);
		}
		return 0;
	}break;

	case WM_INPUT_DEVICE_CHANGE:
	{
		// A controller was connected or disconnected. Windows may reuse the handle for another device
		globals::g_device_cache.erase(reinterpret_cast<HANDLE>(lParam));
		return 0;
	}break;

	case WM_COMMAND:
	{
		switch (HIWORD(wParam))
		{
		case BN_CLICKED:
		{
			switch (LOWORD(wParam))
			{
			case IDC_BUTTON2:
			{
				globals::daemon_is_visible = false;
				ShowWindow(hWnd, SW_HIDE);
			}break;
			case IDC_TESTBUTTON:
			{
				log(L"Attempting to unset Rude Overlay");
				workaroundFalseFullscreenWindows();
			}break;
			default:break;
			}
		}break;
		default:break;
		}
	}break;

	case WM_NOTIFY:
	{
	}break;
	case WM_TIMER:
	{
		switch (wParam)
		{
		case TIMER_MAIN:
		{
			static bool		jitter_detected = false;
			static int		jitter_count = 0;
			static bool		using_fallback = false;
			static int		fallback_count = 0;
			bool			fallback_input = false; // user input was detected by the fallback now
			DWORD			idle_delay = TIMER_MAIN_DELAY_WHEN_IDLE; // interval to use if the user is (still) idle
			DWORD			time_now = GetTickCount();
			LASTINPUTINFO	lii;

			lii.cbSize = sizeof(LASTINPUTINFO);
			GetLastInputInfo(&lii);

			// is the fallback method (GetLastInputInfo() used)
			const bool fallback_allowed = !globals::Prefs.user_idle_mode_ignore_system_wide_fallback_ 
											&& !globals::last_keyboard_input_was_ignored
											&& (lii.dwTime > globals::time_of_last_raw_input) 
											&& (lii.dwTime - globals::time_of_last_raw_input > 1000);

			// WM_INPUT detect and take action on raw input independently.
			// The jitter detection for fallback method need short timer intervals, so
			// speed up when there is new input which was not seen by WM_INPUT
			if (fallback_allowed && lii.dwTime != globals::time_of_last_input_info)
				idle_delay = TIMER_MAIN_DELAY_FALLBACK_CHECK;

			// prioritise Raw Input...
			if (globals::time_of_last_raw_input + 1000 >= globals::time_of_last_input_info)
			{
				using_fallback = false;
				fallback_count = 0;
				globals::last_input = globals::time_of_last_raw_input;
			}

			// but also use GetLastInputInfo() as a fallback, unless the user has 
			// disabled it (some background software can cause false positives here)
			else if (fallback_allowed && globals::timer_main_delay != TIMER_MAIN_DELAY_WHEN_IDLE)
			{
				idle_delay = TIMER_MAIN_DELAY_FALLBACK_CHECK;
				// discover and discard controllers that are jittery (i.e. that send constant updates)
				if (abs((int)(lii.dwTime - globals::time_of_last_input_info - globals::timer_main_delay)) <= 20)
					jitter_count++;
				else
					jitter_count--;
				if (jitter_count > 10)
				{
					jitter_count = 10;
					jitter_detected = true;
				}
				else if (jitter_count < 1)
				{
					jitter_count = 1;
					jitter_detected = false;
				}

				if (time_now - lii.dwTime <= globals::timer_main_delay)
					fallback_count++;
				if (time_now - lii.dwTime > 5000)
					fallback_count--;
				if (fallback_count < 0)
				{
					fallback_count = 0;
					using_fallback = false;
					idle_delay = TIMER_MAIN_DELAY_WHEN_IDLE; // quiet again
				}
				if (fallback_count > 10)
				{
					fallback_count = 10;
					using_fallback = true;
					if (!jitter_detected)
					{
						globals::last_input = time_now;
						fallback_input = true;
						globals::last_activity_source = L"system-wide fallback (GetLastInputInfo)";
					}
				}
			}

			globals::time_of_last_input_info = lii.dwTime;
			

			// update the window, also while the window is hidden
			// The configuration UI reads it. Change this behaviour eventually
			{
				static DWORD	shown_time = MAXDWORD; 
				static bool		fallback_shown = false; 
				static bool		jitter_shown = false;

				// Set idle counter
				DWORD time = (time_now - globals::last_input) / 1000;
				if (time != shown_time)
				{
					shown_time = time;
					SendMessage(GetDlgItem(hWnd, IDC_EDIT3), WM_SETTEXT, 0, (LPARAM)std::to_wstring(time).c_str());
				}

				// Display fallback info
				if (using_fallback != fallback_shown)
				{
					fallback_shown = using_fallback;
					ShowWindow(GetDlgItem(hWnd, IDC_STATIC_FALLBACK), fallback_shown ? SW_SHOW : SW_HIDE);
				}
				if ((using_fallback && jitter_detected) != jitter_shown)
				{
					jitter_shown = !jitter_shown;
					ShowWindow(GetDlgItem(hWnd, IDC_STATIC_JITTER), jitter_shown ? SW_SHOW : SW_HIDE);
				}
			}

			// Set idle status and communicate with service
			if (globals::user_is_idle)
			{
				if (fallback_input)
					setUserActive();
				else if (idle_delay != globals::timer_main_delay)
					setMainTimer(idle_delay);
			}
			else
			{
				if (time_now - globals::last_input <= (TIMER_MAIN_DELAY_WHEN_BUSY+10)) // was there user input during the interval?
				{
					SetTimer(hWnd, TIMER_IDLE, globals::Prefs.user_idle_mode_delay_ * 60 * 1000, (TIMERPROC)NULL);
				}
			}
			return 0;
		}break;

		case TIMER_IDLE:
		{
			if (globals::manual_user_idle_mode == 0)
			{
				if(globals::Prefs.user_idle_mode_disable_while_fullscreen_
					|| globals::Prefs.user_idle_mode_process_control_)
					workaroundFalseFullscreenWindows();
				std::wstring log_message;
				if (globals::last_input != 0 && UIM::preventUIM(globals::Prefs, log_message))
				{
					std::wstring l = L"UIM block: ";
					l += log_message;
					log(l);
					return 0;
				}
			}
			globals::user_is_idle = true;
			setMainTimer(TIMER_MAIN_DELAY_FALLBACK_CHECK);
			communicateWithService(L"useridle", false);
			return 0;
		}break;
		case TIMER_CHECK_PROCESSES:
		{
			DWORD dw = checkRemoteStreamingProcesses();
			if (dw)
				remoteStreamingEvent(dw);
		}break;
		case TIMER_REMOTE_CONNECT:
		{
			KillTimer(hWnd, (UINT_PTR)TIMER_REMOTE_CONNECT);
			globals::windows_power_status_on_when_remote_connect = globals::windows_power_status_on;
			communicateWithService(L"remote_connect", false);
		}break;
		case TIMER_REMOTE_DISCONNECT:
		{		
			KillTimer(hWnd, (UINT_PTR)TIMER_REMOTE_DISCONNECT);
			// Set Windows Power Status
			if (globals::Prefs.remote_streaming_host_prefer_power_off_) {
				DWORD session_id = 0;
				switch (globals::Prefs.remote_streaming_host_end_mode_)
				{
				case PREFS_REMOTE_END_DEFAULT:
					communicateWithService(L"remote_disconnect", false);
					break;
				case PREFS_REMOTE_END_KEEP_OFF:
//					if (ProcessIdToSessionId(GetCurrentProcessId(), &session_id) && session_id == WTSGetActiveConsoleSessionId())
					{
						SendMessage(hWnd, WM_SYSCOMMAND, SC_MONITORPOWER, (LPARAM)2);
						SetTimer(hWnd, (UINT_PTR)TIMER_REMOTE_DISCONNECT2, 1000, (TIMERPROC)NULL);
					}
					break;
				case PREFS_REMOTE_END_RESTORE:
//					if (ProcessIdToSessionId(GetCurrentProcessId(), &session_id) && session_id == WTSGetActiveConsoleSessionId())
					{
						SendMessage(hWnd, WM_SYSCOMMAND, SC_MONITORPOWER, (LPARAM)(globals::windows_power_status_on_when_remote_connect ? -1 : 2));
						SetTimer(hWnd, (UINT_PTR)TIMER_REMOTE_DISCONNECT2, 1000, (TIMERPROC)NULL);
					}
					break;
				default:break;
				}				
			}
			else
				communicateWithService(L"remote_disconnect", false);

		}break;
		case TIMER_REMOTE_DISCONNECT2:
		{
			KillTimer(hWnd, (UINT_PTR)TIMER_REMOTE_DISCONNECT2);
			communicateWithService(L"remote_disconnect", false);
		}break;
		case TIMER_TOPOLOGY_COLLECTION:
		{
			KillTimer(hWnd, (UINT_PTR)TIMER_TOPOLOGY_COLLECTION);
			PostMessage(hWnd, APP_DISPLAYCHANGE, NULL, NULL);
		}break;
		case TIMER_VERSIONCHECK:
		{		
			TCHAR buffer[MAX_PATH] = { 0 };
			KillTimer(hWnd, TIMER_VERSIONCHECK);
			if (globals::Prefs.updater_mode_ == PREFS_UPDATER_OFF)
				break;
			globals::time_of_last_version_check = time(0);
			if (globals::Prefs.updater_mode_ == PREFS_UPDATER_SILENT)
				tools::startScheduledTask(TASK_FOLDER, TASK_UPDATER_SILENT);
			else
			{
				if(GetModuleFileName(NULL, buffer, MAX_PATH))
				{
					std::wstring path = buffer;
					std::wstring::size_type pos = path.find_last_of(L"\\/");
					path = path.substr(0, pos + 1);
					std::wstring exe = path;
					exe += L"LGTVupdater.exe";
					ShellExecute(NULL, L"open", exe.c_str(), L"-versioncheck", path.c_str(), SW_NORMAL);
				}
			}
		}break;
		case TIMER_TOPOLOGY:
		{
			KillTimer(hWnd, TIMER_TOPOLOGY);
			if (!globals::Prefs.topology_support_)
				break;

			int result = verifyTopology();

			if (result == TOPOLOGY_OK || result == TOPOLOGY_UNDETERMINED || result == TOPOLOGY_ERROR)
			{
				PostMessage(hWnd, APP_DISPLAYCHANGE, NULL, NULL);
			}
			else if (result == TOPOLOGY_OK_DISABLE)
			{
				globals::Prefs.topology_support_ = false;
			}
			return 0;
		}break;
		default:break;
		}
	}break;
	case WM_QUERYENDSESSION:
	{
		if (globals::Prefs.shutdown_timing_ == PREFS_SHUTDOWN_TIMING_DELAYED)
			ShutdownBlockReasonCreate(hWnd, L"Delaying shutdown...");
		return false; // because it is a dialog
	}break;
	case WM_POWERBROADCAST:
	{
		switch (wParam)
		{
		case PBT_APMSUSPEND:
		{
			KillTimer(hWnd, TIMER_MAIN);
			KillTimer(hWnd, TIMER_IDLE);
			globals::user_is_idle = false;
			globals::windows_power_status_on = false;
			globals::time_of_last_raw_input = GetTickCount();
			log(L"Suspending system.");
			rawInput_ClearCache();
			return true;
		}break;
		case PBT_APMRESUMEAUTOMATIC:
		{
			globals::user_is_idle = false;
			globals::windows_power_status_on = true;
			globals::time_of_last_raw_input = GetTickCount();
			if (globals::Prefs.user_idle_mode_)
			{
				setMainTimer(TIMER_MAIN_DELAY_WHEN_BUSY);
				SetTimer(hWnd, TIMER_IDLE, globals::Prefs.user_idle_mode_delay_ * 60 * 1000, (TIMERPROC)NULL);
			}
			log(L"Resuming system.");
			rawInput_ClearCache();
			if (globals::Prefs.updater_mode_ != PREFS_UPDATER_OFF)
				if (time(0) - globals::time_of_last_version_check >= (24 * 60 * 60)) // check only once per 24h
					SetTimer(globals::h_main_wnd, TIMER_VERSIONCHECK, TIMER_VERSIONCHECK_DELAY, (TIMERPROC)NULL);
			return true;
		}break;
		case PBT_POWERSETTINGCHANGE:
		{
			if (lParam)
			{
				POWERBROADCAST_SETTING* PBS = NULL;
				PBS = (POWERBROADCAST_SETTING*)lParam;
				if (PBS->PowerSetting == GUID_CONSOLE_DISPLAY_STATE)
				{
					if (PBS->Data[0] == 0)
					{
						log(L"System requests displays OFF.");
						globals::windows_power_status_on = false;
					}
					else if (PBS->Data[0] == 2)
					{
						log(L"System requests displays OFF(DIMMED).");
						globals::windows_power_status_on = false;
					}
					else
					{
						globals::user_is_idle = false;
						globals::windows_power_status_on = true;
						globals::time_of_last_raw_input = GetTickCount();
						if (globals::Prefs.user_idle_mode_)
						{
							setMainTimer(TIMER_MAIN_DELAY_WHEN_BUSY);
							SetTimer(hWnd, TIMER_IDLE, globals::Prefs.user_idle_mode_delay_ * 60 * 1000, (TIMERPROC)NULL);
						}
						rawInput_ClearCache();
						log(L"System requests displays ON.");
					}
					return true;
				}
			}
		}break;

		default:break;
		}
	}break;
	case APP_DISPLAYCHANGE:
	{
		globals::time_of_last_topology_change = time(0);
		checkDisplayTopology();
	}break;
	case WM_DISPLAYCHANGE:
	{
		if (globals::Prefs.topology_support_)
		{
			time_t now = time(0);
			if (now - globals::time_of_last_topology_change > 10)
			{
				PostMessage(hWnd, APP_DISPLAYCHANGE, NULL, NULL);
			}
			else
			{
				globals::time_of_last_topology_change = now;
				SetTimer(hWnd, TIMER_TOPOLOGY_COLLECTION, TIMER_TOPOLOGY_COLLECTION_DELAY, (TIMERPROC)NULL);
			}
		}
		
	}break;
	case WM_DEVICECHANGE:
	{
		//clear and rebuild the raw input cache whenever a controller was connected/disconnected.
		rawInput_ClearCache();
		if (globals::Prefs.user_idle_mode_)
			rawInput_RegisterDevices(hWnd);

		// check for controller associated with gamestream
		if (globals::Prefs.remote_streaming_host_support_ && lParam && wParam)
		{
			PDEV_BROADCAST_HDR lpdb = (PDEV_BROADCAST_HDR)lParam;
			PDEV_BROADCAST_DEVICEINTERFACE lpdbv = (PDEV_BROADCAST_DEVICEINTERFACE)lpdb;
			std::wstring path;
			if (lpdb->dbch_devicetype == DBT_DEVTYP_DEVICEINTERFACE)
			{
				path = std::wstring(lpdbv->dbcc_name);
				transform(path.begin(), path.end(), path.begin(), ::tolower);

				switch (wParam)
				{
				case DBT_DEVICEARRIVAL:
				{
					for (auto& dev : Remote.stream_usb_list_gamestream)
					{
						if (path.find(dev, 0) != std::wstring::npos)
						{
							remoteStreamingEvent(REMOTE_NVIDIA_CONNECTED);
							return true;
						}
					}
				}break;
				case DBT_DEVICEREMOVECOMPLETE:
				{
					for (auto& dev : Remote.stream_usb_list_gamestream)
					{
						if (path.find(dev, 0) != std::wstring::npos)
						{
							remoteStreamingEvent(REMOTE_NVIDIA_NOT_CONNECTED);
							return true;
						}
					}
				}break;
				default:break;
				}
			}
		}
	}break;
	case WM_WTSSESSION_CHANGE:
	{
		if(!wParam)
			break;
		if (wParam == WTS_REMOTE_CONNECT)
		{
			remoteStreamingEvent(REMOTE_RDP_CONNECTED);
		}
		else if (wParam == WTS_REMOTE_DISCONNECT)
		{
			remoteStreamingEvent(REMOTE_RDP_NOT_CONNECTED);
		}
	}break;
	case WM_SIZE: {
		if (!lParam)
			break;
		int width = LOWORD(lParam);
		int height = HIWORD(lParam);

		// Adjust the size of the edit control
		// the log and the idle counter are text boxes inside rounded cards
		RECT log_card = { 12, 12, width - 12, height - 86 };
		RECT idle_card = { 12, height - 40, 132, height - 10 };
		globals::cards = { log_card, idle_card };
		window_theme::placeInCard(GetDlgItem(hWnd, IDC_EDIT), log_card, 8, 6);
		window_theme::placeInCard(GetDlgItem(hWnd, IDC_EDIT3), idle_card, 8, 6);
		SetWindowPos(GetDlgItem(hWnd, IDC_BUTTON2), nullptr, width - 102, height - 40, 90, 30, SWP_NOZORDER);
		SetWindowPos(GetDlgItem(hWnd, IDC_TESTBUTTON), nullptr, width - 102, height - 76, 90, 30, SWP_NOZORDER);
		SetWindowPos(GetDlgItem(hWnd, IDC_DESC), nullptr, 12, height - 78, 124, 34, SWP_NOZORDER);
		SetWindowPos(GetDlgItem(hWnd, IDC_STATIC_FALLBACK), nullptr, 144, height - 72, 160, 20, SWP_NOZORDER);
		SetWindowPos(GetDlgItem(hWnd, IDC_STATIC_JITTER), nullptr, 144, height - 44, 160, 20, SWP_NOZORDER);
		InvalidateRect(hWnd, NULL, TRUE);
		break;
	}
	case WM_GETMINMAXINFO: {
		MINMAXINFO* pMinMaxInfo = (MINMAXINFO*)lParam;

		// Set the minimum width and height
		pMinMaxInfo->ptMinTrackSize.x = 430;
		pMinMaxInfo->ptMinTrackSize.y = 250;
		return 0; // Return 0 to indicate the message was handled
	}
	case WM_COPYDATA:
	{

		if (!lParam)
			return true;

		//thread safe
		while (!globals::copydata_mutex_.try_lock())
			Sleep(COPYDATA_MUTEX_WAIT);

		std::wstring received_command_line;
		COPYDATASTRUCT* pcds = (COPYDATASTRUCT*)lParam;

		if (pcds->dwData == NOTIFY_NEW_COMMANDLINE)
		{
			if (pcds->cbData == 0)
			{
				SetForegroundWindow(hWnd);
				globals::copydata_mutex_.unlock();
				return true;
			}
			received_command_line = (WCHAR*)pcds->lpData;
			if (received_command_line.size() == 0)
			{
				globals::copydata_mutex_.unlock();
				return true;
			}
			communicateWithService(received_command_line, true);
			Sleep(20);
		}
		globals::copydata_mutex_.unlock();
		return true;
	}break;
	case WM_DRAWITEM:
	{
		return window_theme::onDrawItem(lParam, globals::theme);
	}break;
	case WM_CTLCOLORSTATIC:
	case WM_CTLCOLOREDIT:
	case WM_CTLCOLORBTN:
	{
		if ((HWND)lParam == GetDlgItem(hWnd, IDC_EDIT3))	// the idle counter is a label inside a card
			return window_theme::onCardCtlColor((HDC)wParam, globals::theme);
		return window_theme::onCtlColor((HDC)wParam, (HWND)lParam, globals::theme);
	}break;
	case WM_PAINT:
	{
		RECT rc = { 0 };
		GetClientRect(hWnd, &rc);
		PAINTSTRUCT ps;
		//		PAINTSTRUCT psPaint;
		InvalidateRect(hWnd, NULL, false);
		InvalidateRect(GetDlgItem(hWnd, IDC_DESC), NULL, true);
		InvalidateRect(GetDlgItem(hWnd, IDC_TESTBUTTON), NULL, true);
		//		GetClientRect(hWnd, &rc);
		int width = rc.right;
		int height = rc.bottom;
		HDC hdc = BeginPaint(hWnd, &ps);
		HDC backbuffDC = CreateCompatibleDC(hdc);
		HBITMAP backbuffer = CreateCompatibleBitmap(hdc, width, height);
		int savedDC = SaveDC(backbuffDC);
		SelectObject(backbuffDC, backbuffer);

		FillRect(backbuffDC, &rc, (HBRUSH)globals::h_backbrush);
		for (auto const& card : globals::cards)
			window_theme::paintCard(backbuffDC, card, globals::theme);

		BitBlt(hdc, 0, 0, width, height, backbuffDC, 0, 0, SRCCOPY);
		RestoreDC(backbuffDC, savedDC);

		DeleteObject(backbuffer);
		DeleteDC(backbuffDC);

		ReleaseDC(hWnd, hdc);
		EndPaint(hWnd, &ps);
		return 0;
	}break;
	case WM_ERASEBKGND:
	{
		return true;
	}break;
	case WM_CLOSE:
	{
		DestroyWindow(hWnd);
	}break;
	case WM_ENDSESSION: //PC is shutting down so let's do some cleaning up
	{
		if (globals::Prefs.shutdown_timing_ == PREFS_SHUTDOWN_TIMING_DELAYED)
		{
			Sleep(7000);
			ShutdownBlockReasonDestroy(hWnd);
		}
	}break;
	case WM_DESTROY:
	{
		PostMessage(HWND_BROADCAST, globals::custom_updater_close_message, NULL, (LPARAM)1);
		PostQuitMessage(0);
	}break;
	default:
		return false;
	}
	return true;
}

//   If the application is already running, tell other process to exit
void closeExistingProcess(void)
{
	PostMessage(HWND_BROADCAST, globals::custom_daemon_close_message, NULL, NULL);
	return;
}
//   communicate with service via IPC
void communicateWithService(std::wstring sData, bool is_command_line)
{
	if (sData.size() == 0)
		return;
	std::wstring message;
	if(!is_command_line)
	{
		message = L"-daemon ";
		if (globals::session_id.size() > 0)
		{
			message += tools::widen(globals::session_id);
			message += L" ";
		}
		else
		{
			message += L"unknown_id";
			message += L" ";
		}
	}
	message += sData;

	int max_wait = 1000;
	while (!globals::p_pipe_client->send(message) && max_wait > 0)
	{
		Sleep(25);
		max_wait -= 25;
	}
	if (max_wait <= 0)
		log(L"Failed to connect to named pipe. Service may be stopped.");
	else
		log(message);
	return;
}

void log(std::wstring input)
{
	time_t rawtime;
	struct tm timeinfo;
	char buffer[80];

	std::time(&rawtime);
	localtime_s(&timeinfo, &rawtime);

	strftime(buffer, 80, "%a %H:%M:%S > ", &timeinfo);
	puts(buffer);

	std::wstring logmess = tools::widen(buffer);
	logmess += input;
	logmess += L"\r\n";

	int text_len = (int)SendMessage(GetDlgItem(globals::h_main_wnd, IDC_EDIT), WM_GETTEXTLENGTH, 0, 0);
	if (text_len > 20000)
	{
		std::wstring buf = tools::getWndText(GetDlgItem(globals::h_main_wnd, IDC_EDIT));
		buf = buf.substr(10000);
		size_t find = buf.find_first_of('\n');
		if (find != std::wstring::npos)
			buf = buf.substr(find + 1);
		SetWindowText(GetDlgItem(globals::h_main_wnd, IDC_EDIT), buf.c_str());
		text_len = (int)SendMessage(GetDlgItem(globals::h_main_wnd, IDC_EDIT), WM_GETTEXTLENGTH, 0, 0);
	}
	SendMessage(GetDlgItem(globals::h_main_wnd, IDC_EDIT), EM_SETSEL, (WPARAM)text_len, (LPARAM)text_len);
	SendMessage(GetDlgItem(globals::h_main_wnd, IDC_EDIT), EM_REPLACESEL, FALSE, (LPARAM)logmess.c_str());
	InvalidateRect(GetDlgItem(globals::h_main_wnd, IDC_EDIT), NULL, true);
	UpdateWindow(GetDlgItem(globals::h_main_wnd, IDC_EDIT));
	return;
}

// get a vector of all currently active LG displays
std::vector<DisplayInfo> queryDisplays()
{
	std::vector<DisplayInfo> targets;

	//populate targets struct with information about attached displays
	EnumDisplayMonitors(NULL, NULL, meproc, (LPARAM)&targets);

	return targets;
}
static BOOL CALLBACK meproc(HMONITOR hMonitor, HDC hdc, LPRECT lprcMonitor, LPARAM pData)
{
	if (!pData)
		return false;
	std::vector<DisplayInfo>* targets = (std::vector<DisplayInfo> *) pData;
	UINT32 requiredPaths, requiredModes;
	std::vector<DISPLAYCONFIG_PATH_INFO> paths;
	std::vector<DISPLAYCONFIG_MODE_INFO> modes;
	MONITORINFOEX mi;
	LONG isError = ERROR_INSUFFICIENT_BUFFER;

	ZeroMemory(&mi, sizeof(mi));
	mi.cbSize = sizeof(mi);
	if (!GetMonitorInfo(hMonitor, &mi))
		return false;
	if(GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &requiredPaths, &requiredModes) != ERROR_SUCCESS)
	{
		targets->clear();
		return false;
	}

	paths.resize(requiredPaths);
	modes.resize(requiredModes);

	if(QueryDisplayConfig(QDC_ONLY_ACTIVE_PATHS, &requiredPaths, paths.data(), &requiredModes, modes.data(), NULL) != ERROR_SUCCESS)
	{
		targets->clear();
		return false;
	}
	paths.resize(requiredPaths);
	modes.resize(requiredModes);

	for (auto& p : paths)
	{
		DISPLAYCONFIG_SOURCE_DEVICE_NAME sourceName;
		sourceName.header.type = DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME;
		sourceName.header.size = sizeof(sourceName);
		sourceName.header.adapterId = p.sourceInfo.adapterId;
		sourceName.header.id = p.sourceInfo.id;

		if(DisplayConfigGetDeviceInfo(&sourceName.header) == ERROR_SUCCESS)
		{
			if (wcscmp(mi.szDevice, sourceName.viewGdiDeviceName) == 0)
			{
				DISPLAYCONFIG_TARGET_DEVICE_NAME name;
				name.header.type = DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME;
				name.header.size = sizeof(name);
				name.header.adapterId = p.sourceInfo.adapterId;
				name.header.id = p.targetInfo.id;
				if(DisplayConfigGetDeviceInfo(&name.header) == ERROR_SUCCESS)
				{
					std::wstring FriendlyName = name.monitorFriendlyDeviceName;
					transform(FriendlyName.begin(), FriendlyName.end(), FriendlyName.begin(), ::tolower);
					if (FriendlyName.find(L"lg tv") != std::wstring::npos)
					{
						DisplayInfo di;
						di.monitorinfo = mi;
						di.hMonitor = hMonitor;
						di.hdcMonitor = hdc;
						di.rcMonitor2 = *(LPRECT)lprcMonitor;
						di.target = name;
						targets->push_back(di);
					}
				}
			}
		}
	}
	return true;
}
bool checkDisplayTopology(void)
{
	std::wstring top;
	top = L"topology state ";
	if (globals::Prefs.devices_.size() == 0)
		return false;
	std::vector<DisplayInfo> displays = queryDisplays();
	std::vector<bool> device_active(globals::Prefs.devices_.size(), false);

	if (displays.size() > 0)
	{
		for (auto& disp : displays)
		{
			bool match = false;
			for (size_t i = 0; i < globals::Prefs.devices_.size(); i++)
			{
				std::string ActiveDisplay = tools::tolower(tools::narrow(disp.target.monitorDevicePath));
				std::string DeviceString = tools::tolower(globals::Prefs.devices_[i].uniqueDeviceKey);
				if(DeviceString != "")
				{
					if (ActiveDisplay == DeviceString)
					{
						top += tools::widen(globals::Prefs.devices_[i].id);
						top += L" ";
						device_active[i] = true;
						match = true;
					}
				}
			}
			if (!match)
			{
				std::wstring name = disp.target.monitorFriendlyDeviceName;
				size_t pos;
				while ((pos = name.find(L" -")) != std::wstring::npos) // the service splits messages into commands at " -"
					name.replace(pos, 2, L" ");
				log(L"Warning! The active LG display \"" + name + L"\" does not match any configured device.");
				communicateWithService(L"topology unmatched " + name, false);
			}
		}
	}

	std::vector<std::string> available;
	if (queryAvailableTargets(available))
	{
		std::wstring missing;
		for (size_t i = 0; i < globals::Prefs.devices_.size(); i++)
		{
			std::string DeviceString = tools::tolower(globals::Prefs.devices_[i].uniqueDeviceKey);
			if (device_active[i] || DeviceString == "")
				continue;
			if (std::find(available.begin(), available.end(), DeviceString) == available.end())
			{
				missing += tools::widen(globals::Prefs.devices_[i].id);
				missing += L" ";
			}
		}
		if (!missing.empty())
		{
			top += L"missing ";
			top += missing;
		}
	}
	else
		log(L"Warning! Could not query the display targets. TVs that are not active are treated as inactive.");

	communicateWithService(top, false);
	return true;
}

// get the device paths (lower case) of all display targets that Windows has available, active or not
bool queryAvailableTargets(std::vector<std::string>& device_paths)
{
	UINT32 path_count = 0, mode_count = 0;
	std::vector<DISPLAYCONFIG_PATH_INFO> paths;
	std::vector<DISPLAYCONFIG_MODE_INFO> modes;
	LONG result = ERROR_INSUFFICIENT_BUFFER;

	while (result == ERROR_INSUFFICIENT_BUFFER)
	{
		if (GetDisplayConfigBufferSizes(QDC_ALL_PATHS, &path_count, &mode_count) != ERROR_SUCCESS)
			return false;
		paths.resize(path_count);
		modes.resize(mode_count);
		result = QueryDisplayConfig(QDC_ALL_PATHS, &path_count, paths.data(), &mode_count, modes.data(), NULL);
	}
	if (result != ERROR_SUCCESS)
		return false;
	paths.resize(path_count);

	for (auto& p : paths)
	{
		if (!p.targetInfo.targetAvailable)
			continue;
		DISPLAYCONFIG_TARGET_DEVICE_NAME name = {};
		name.header.type = DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME;
		name.header.size = sizeof(name);
		name.header.adapterId = p.targetInfo.adapterId;
		name.header.id = p.targetInfo.id;
		if (DisplayConfigGetDeviceInfo(&name.header) == ERROR_SUCCESS)
			device_paths.push_back(tools::tolower(tools::narrow(name.monitorDevicePath)));
	}
	return true;
}

int verifyTopology(void)
{
	bool match = false;

	if (!globals::Prefs.topology_support_)
		return TOPOLOGY_OK_DISABLE;
	if (globals::Prefs.devices_.size() == 0)
		return TOPOLOGY_OK_DISABLE;

	std::vector<DisplayInfo> displays = queryDisplays();
	if (displays.size() == 0)
		return TOPOLOGY_UNDETERMINED;

	for (auto& disp : displays)
	{
		match = false;

		for (auto& dev : globals::Prefs.devices_)
		{
			std::string ActiveDisplay = tools::narrow(disp.target.monitorDevicePath);
			std::string DeviceString = dev.uniqueDeviceKey;
			transform(ActiveDisplay.begin(), ActiveDisplay.end(), ActiveDisplay.begin(), ::tolower);
			transform(DeviceString.begin(), DeviceString.end(), DeviceString.begin(), ::tolower);
			if (ActiveDisplay == DeviceString)
				match = true;
		}
		if (!match)
			return TOPOLOGY_ERROR;
	}
	return TOPOLOGY_OK;
}

DWORD checkRemoteStreamingProcesses(void)
{
	bool bStreamingProcessFound = false;
	bool bSunshineSvcProcessFound = false;
	DWORD ReturnValue = 0;

	// Iterate over currently running processes
	PROCESSENTRY32 entry;
	entry.dwSize = sizeof(PROCESSENTRY32);
	const auto snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, NULL);
	if (!Process32First(snapshot, &entry)) {
		CloseHandle(snapshot);
		log(L"Failed to iterate running processes");
		return NULL;
	}
	do
	{
		// look for currently running known streaming processes
		if (globals::Prefs.remote_streaming_host_support_ && !bStreamingProcessFound)
			for (auto& w : Remote.stream_proc_list)
				if (!_tcsicmp(entry.szExeFile, w.c_str()))
					bStreamingProcessFound = true;

		// look for currently running sushine service process
		if (globals::Prefs.remote_streaming_host_support_ && !bSunshineSvcProcessFound)
			if (!_tcsicmp(entry.szExeFile, SUNSHINE_FILE_SVC))
				bSunshineSvcProcessFound = true;
	} while (!(bStreamingProcessFound && bSunshineSvcProcessFound) && Process32Next(snapshot, &entry));

	CloseHandle(snapshot);

	// was sunshine service found currently running?
	if (bSunshineSvcProcessFound)
	{
		for (size_t index = 0; index < Remote.Sunshine_Log_Files.size(); index++)
		{
			if (Remote.Sunshine_Log_Files[index] == "")
				continue;

			// Vibepollo starts a new log file for every session, so re-resolve which file is
			// currently being written to.
			std::string logfile = sunshine_GetActiveLogFile(Remote.Sunshine_Log_Files[index]);
			if (logfile == "")
				continue;
			if (logfile != Remote.Sunshine_Log_Active[index])
			{
				Remote.Sunshine_Log_Active[index] = logfile;
				Remote.Sunshine_Log_Sizes[index] = 0;
			}

			uintmax_t Size = 0;
			try
			{
				Size = std::filesystem::file_size(std::filesystem::path(logfile));
			}
			catch (...)
			{
				continue;
			}
			if (Size == Remote.Sunshine_Log_Sizes[index])
				continue;
			Remote.Sunshine_Log_Sizes[index] = Size;

			DWORD val = sunshine_CheckLog(logfile);
			if (val == REMOTE_SUNSHINE_CONNECTED)
				ReturnValue |= sunshine_ConnectFlag(index, true);
			else if (val == REMOTE_SUNSHINE_NOT_CONNECTED)
				ReturnValue |= sunshine_ConnectFlag(index, false);
		}
	}
	else
		ReturnValue |= REMOTE_SUNSHINE_NOT_CONNECTED | REMOTE_APOLLO_NOT_CONNECTED | REMOTE_VIBEPOLLO_NOT_CONNECTED;

	// was a remote streaming process currently running?
	ReturnValue |= bStreamingProcessFound ? REMOTE_STEAM_CONNECTED : REMOTE_STEAM_NOT_CONNECTED;

	return ReturnValue;
}
bool isFullscreenApplicationRunning(void)
{
//	workaroundFalseFullscreenWindows();

	QUERY_USER_NOTIFICATION_STATE pquns;

	if (SHQueryUserNotificationState(&pquns) == S_OK)
	{
		if (pquns == QUNS_RUNNING_D3D_FULL_SCREEN ||
			pquns == QUNS_PRESENTATION_MODE ||
			pquns == QUNS_BUSY ||
			pquns == QUNS_APP)
		{
			return true;
		}
	}
	return false;
}
void workaroundFalseFullscreenWindows(void)
{
	EnumWindows(enumWindowsProc, 0);
}
static BOOL	CALLBACK	enumWindowsProc(HWND hWnd, LPARAM lParam)
{
	if (!IsWindowVisible(hWnd))
		return true;

	const wchar_t* const nonRude = L"NonRudeHWND";
	{
		std::wstring window_name = tools::getWndText(hWnd);
		transform(window_name.begin(), window_name.end(), window_name.begin(), ::tolower);
		if (window_name.find(L"nvidia geforce overlay") != std::wstring::npos)
		{
			if (GetProp(hWnd, nonRude) == NULL)
			{
				if (SetProp(hWnd, nonRude, INVALID_HANDLE_VALUE))
				{
					DWORD recipients = BSM_APPLICATIONS;
					if (BroadcastSystemMessage(BSF_POSTMESSAGE | BSF_IGNORECURRENTTASK, &recipients, globals::custom_shellhook_message, HSHELL_UNDOCUMENTED_FULLSCREEN_EXIT, (LPARAM)hWnd) < 0)
					{
						log(L"BroadcastSystemMessage() failed");
					}
					else {
						communicateWithService(L"gfe", false);
						log(L"Unset NVIDIA GFE overlay fullscreen");
					}

					return false;
				}
			}
		}
	}
	return true;
}
void remoteStreamingEvent(DWORD dwType)
{
	if (globals::Prefs.remote_streaming_host_support_)
	{
		bool bCurrentlyConnected = Remote.bRemoteCurrentStatusSteam || Remote.bRemoteCurrentStatusNvidia || Remote.bRemoteCurrentStatusRDP || Remote.bRemoteCurrentStatusSunshine || Remote.bRemoteCurrentStatusApollo || Remote.bRemoteCurrentStatusVibepollo;

		if (dwType & REMOTE_STEAM_CONNECTED)
		{
			if (!Remote.bRemoteCurrentStatusSteam)
			{
				log(L"Steam gamestream connected.");
				Remote.bRemoteCurrentStatusSteam = true;
			}
		}
		else if (dwType & REMOTE_STEAM_NOT_CONNECTED)
		{
			if (Remote.bRemoteCurrentStatusSteam)
			{
				log(L"Steam gamestream disconnected.");
				Remote.bRemoteCurrentStatusSteam = false;
			}
		}
		if (dwType & REMOTE_NVIDIA_CONNECTED)
		{
			if (!Remote.bRemoteCurrentStatusNvidia)
			{
				log(L"nVidia gamestream connected.");
				Remote.bRemoteCurrentStatusNvidia = true;
			}
		}
		else if (dwType & REMOTE_NVIDIA_NOT_CONNECTED)
		{
			if (Remote.bRemoteCurrentStatusNvidia)
			{
				log(L"nVidia gamestream disconnected.");
				Remote.bRemoteCurrentStatusNvidia = false;
			}
		}
		if (dwType & REMOTE_SUNSHINE_CONNECTED)
		{
			if (!Remote.bRemoteCurrentStatusSunshine)
			{
				log(L"Sunshine gamestream connected.");
				Remote.bRemoteCurrentStatusSunshine = true;
			}
		}
		else if (dwType & REMOTE_SUNSHINE_NOT_CONNECTED)
		{
			if (Remote.bRemoteCurrentStatusSunshine)
			{
				log(L"Sunshine gamestream disconnected.");
				Remote.bRemoteCurrentStatusSunshine = false;
			}
		}
		if (dwType & REMOTE_APOLLO_CONNECTED)
		{
			if (!Remote.bRemoteCurrentStatusApollo)
			{
				log(L"Apollo gamestream connected.");
				Remote.bRemoteCurrentStatusApollo = true;
			}
		}
		else if (dwType & REMOTE_APOLLO_NOT_CONNECTED)
		{
			if (Remote.bRemoteCurrentStatusApollo)
			{
				log(L"Apollo gamestream disconnected.");
				Remote.bRemoteCurrentStatusApollo = false;
			}
		}
		if (dwType & REMOTE_VIBEPOLLO_CONNECTED)
		{
			if (!Remote.bRemoteCurrentStatusVibepollo)
			{
				log(L"Vibepollo gamestream connected.");
				Remote.bRemoteCurrentStatusVibepollo = true;
			}
		}
		else if (dwType & REMOTE_VIBEPOLLO_NOT_CONNECTED)
		{
			if (Remote.bRemoteCurrentStatusVibepollo)
			{
				log(L"Vibepollo gamestream disconnected.");
				Remote.bRemoteCurrentStatusVibepollo = false;
			}
		}
		if (dwType & REMOTE_RDP_CONNECTED)
		{
			if (!Remote.bRemoteCurrentStatusRDP)
			{
				log(L"RDP connected.");
				Remote.bRemoteCurrentStatusRDP = true;
			}
		}
		else if (dwType & REMOTE_RDP_NOT_CONNECTED)
		{
			if (Remote.bRemoteCurrentStatusRDP)
			{
				log(L"RDP disconnected.");
				Remote.bRemoteCurrentStatusRDP = false;
			}
		}
		bool bConnect = Remote.bRemoteCurrentStatusSteam || Remote.bRemoteCurrentStatusNvidia || Remote.bRemoteCurrentStatusRDP || Remote.bRemoteCurrentStatusSunshine || Remote.bRemoteCurrentStatusApollo || Remote.bRemoteCurrentStatusVibepollo;

		if (bCurrentlyConnected && !bConnect)
			SetTimer(globals::h_main_wnd, (UINT_PTR)TIMER_REMOTE_DISCONNECT, Remote.bRemoteCurrentStatusRDP ? (TIMER_REMOTE_DELAY * 4) : TIMER_REMOTE_DELAY, (TIMERPROC)NULL);
		else if (!bCurrentlyConnected && bConnect)
			SetTimer(globals::h_main_wnd, (UINT_PTR)TIMER_REMOTE_CONNECT, TIMER_REMOTE_DELAY, (TIMERPROC)NULL);
	}
	return;
}

// Map an index into Remote.sunshine_list onto the connect/disconnect flag of that host.
DWORD sunshine_ConnectFlag(size_t index, bool connected)
{
	switch (index)
	{
	case SUNSHINE_INDEX_APOLLO:
		return connected ? REMOTE_APOLLO_CONNECTED : REMOTE_APOLLO_NOT_CONNECTED;
	case SUNSHINE_INDEX_VIBEPOLLO:
		return connected ? REMOTE_VIBEPOLLO_CONNECTED : REMOTE_VIBEPOLLO_NOT_CONNECTED;
	default:
		return connected ? REMOTE_SUNSHINE_CONNECTED : REMOTE_SUNSHINE_NOT_CONNECTED;
	}
}

// Sunshine and Apollo append to one fixed log file. Vibepollo instead writes one log file per
// session into a "logs" subdirectory, named "<stem>-<yyyymmdd>-<hhmmss>-<ms>.log", so the file
// to watch changes whenever the service restarts. Return the log file which is currently
// being written to, or "" when there is none.
std::string sunshine_GetActiveLogFile(std::string configured_log_file)
{
	if (configured_log_file == "")
		return "";
	try
	{
		std::filesystem::path configured(configured_log_file);
		std::filesystem::path logs_dir;
		std::string prefix;
		if (configured.has_extension())
		{
			logs_dir = configured.parent_path() / SUNSHINE_DIR_LOGS;
			prefix = configured.stem().string() + "-";
		}
		else // log_path pointing at a directory
		{
			logs_dir = configured;
			prefix = "sunshine-";
		}

		if (std::filesystem::is_directory(logs_dir))
		{
			// the session label is fixed width, so the newest file is the last one alphabetically
			std::string newest_name;
			std::filesystem::path newest;
			for (const auto& entry : std::filesystem::directory_iterator(logs_dir))
			{
				if (!entry.is_regular_file() || entry.path().extension() != ".log")
					continue;
				std::string name = entry.path().filename().string();
				if (name.rfind(prefix, 0) != 0)
					continue;
				if (newest_name == "" || name > newest_name)
				{
					newest_name = name;
					newest = entry.path();
				}
			}
			if (newest_name != "")
				return newest.string();
		}
		if (std::filesystem::is_regular_file(configured))
			return configured_log_file;
	}
	catch (...) {}
	return "";
}

DWORD sunshine_CheckLog(std::string input_file)
{
	std::string log;
	std::ifstream t(input_file);
	if (t.is_open())
	{
		std::stringstream buffer;
		// only the tail is of interest, but a log file which was just created can be shorter
		t.seekg(0, std::ios_base::end);
		std::streamoff file_size = t.tellg();
		t.seekg(file_size > 5000 ? file_size - 5000 : 0, std::ios_base::beg);
		buffer << t.rdbuf();
		std::string log = buffer.str();
		t.close();

		int type;
		size_t pos_connect = log.rfind("CLIENT CONNECTED");
		size_t pos_disconnect = log.rfind("CLIENT DISCONNECTED");
		if (pos_connect == std::string::npos && pos_disconnect == std::string::npos)
			return 0;
		else if (pos_connect == std::string::npos)
			type = REMOTE_SUNSHINE_NOT_CONNECTED;
		else if (pos_disconnect == std::string::npos)
			type = REMOTE_SUNSHINE_CONNECTED;
		else
			type = (pos_connect > pos_disconnect) ? REMOTE_SUNSHINE_CONNECTED : REMOTE_SUNSHINE_NOT_CONNECTED;

		size_t begin = log.rfind("[", type == REMOTE_SUNSHINE_CONNECTED ? pos_connect : pos_disconnect);
		std::string time = log.substr(begin + 1, 19); //2023:02:02:00:04:38
		time[4] = '-';
		time[7] = '-';
		time[10] = ' ';
		time += ".000"; //2023-02-02 00:04:38.000
		std::tm tmTime = boost::posix_time::to_tm(boost::posix_time::time_from_string(time));

		time_t entry_time = mktime(&tmTime);
		time_t now_time = std::time(0);
		double seconds = difftime(now_time, entry_time);
		if (seconds < (DOUBLE)10)
			return type;
	}
	return 0;
}

std::vector<std::string> sunshine_GetLogFiles()
{
	std::string Sunshine_Config;
	std::string configuration_path;
	std::string configuration_text;
	std::vector<std::string> log_files(Remote.sunshine_list.size(), "");

	for(int i = 0; i<Remote.sunshine_list.size();i++)
	{
		HKEY hKey = NULL;
		LPCSTR pszSubkey = Remote.sunshine_list[i].registry_key.c_str();
		LPCSTR pszValueName = Remote.sunshine_list[i].registry_value.c_str();
		//Get sunshine install path from registry
		if (RegOpenKeyExA(HKEY_LOCAL_MACHINE, pszSubkey, 0, KEY_READ | KEY_WOW64_64KEY, &hKey) == ERROR_SUCCESS)
		{
			// Buffer to store string read from registry
			CHAR szValue[MAX_PATH];
			DWORD cbValueLength = sizeof(szValue);

			// Query string value
			if (RegQueryValueExA(hKey, pszValueName, NULL, NULL, reinterpret_cast<LPBYTE>(&szValue), &cbValueLength) == ERROR_SUCCESS)
			{
				configuration_path = szValue;
				while (configuration_path.length() > 0 && configuration_path.back() == '\\')
					configuration_path.pop_back();
				configuration_path += "\\config\\";
				Sunshine_Config = configuration_path;
				Sunshine_Config += SUNSHINE_FILE_CONF;

				//open the configuration file
				std::ifstream t(Sunshine_Config);
				if (t.is_open())
				{
					std::stringstream buffer;
					buffer << t.rdbuf();
					configuration_text = buffer.str();
					t.close();

					std::string s = sunshine_GetConfVal(configuration_text, "min_log_level");
					if (s != "" && s != "2" && s != "1" && s != "0")
					{
						log(L"Logging need to be at minimum on level \"info\" in Sunshine/Apollo.");
						continue;
					}

					s = sunshine_GetConfVal(configuration_text, "log_path");
					if (s == "") //DEFAULT
					{
						std::string log_file = configuration_path;
						log_file += SUNSHINE_FILE_LOG;
						log_files[i] = log_file;
					}
					else
					{
						std::filesystem::path log_p(s);
						std::filesystem::current_path(configuration_path);
						std::filesystem::path log_abs(std::filesystem::absolute(log_p));
						std::string log_file = log_abs.string();
						log_files[i] = log_file;
					}
				}
			}
		}
		if (hKey)
			RegCloseKey(hKey);
	}

	// Vibepollo installs into the Apollo directory and may leave an Apollo registry key behind,
	// which would resolve the same log file twice. Keep the last (most specific) match only.
	for (size_t i = 1; i < log_files.size(); i++)
		for (size_t j = 0; j < i; j++)
			if (log_files[i] != "" && log_files[i] == log_files[j])
				log_files[j] = "";

	return log_files;
}

std::string sunshine_GetConfVal(std::string buf, std::string conf_item)
{
	conf_item += " = ";
	size_t pos = buf.find(conf_item);
	if (pos != std::string::npos)
	{
		size_t newl = buf.find("\n", pos);
		if (newl == std::string::npos)
			return buf.substr(pos + conf_item.length());
		else
			return buf.substr(pos + conf_item.length(), newl - (pos + conf_item.length()));
	}
	return "";
}
void ipcCallback(std::wstring message, LPVOID pt)
{
	return;
}

bool isWindowElevated(HWND hWnd) {
	DWORD processId = 0;
	HANDLE hProcess = nullptr;
	HANDLE hToken = nullptr;
	bool isElevated = false;

	if (hWnd == NULL)
		return false;

	// Get process ID from window handle
	GetWindowThreadProcessId(hWnd, &processId);

	// Open the process with query limited information access
	hProcess = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, FALSE, processId);
	if (!hProcess) {
		return false;
	}

	// Get the process token
	if (!OpenProcessToken(hProcess, TOKEN_QUERY, &hToken)) {
		CloseHandle(hProcess);
		return false;
	}

	// Check token elevation status
	TOKEN_ELEVATION_TYPE elevationType;
	DWORD dwSize;
	if (GetTokenInformation(hToken, TokenElevationType,
		&elevationType, sizeof(elevationType), &dwSize)) {
		isElevated = (elevationType == TokenElevationTypeFull);
	}

	// Clean up handles
	CloseHandle(hToken);
	CloseHandle(hProcess);

	return isElevated;
}

void setMainTimer(DWORD delay)
{
	globals::timer_main_delay = delay;
	SetTimer(globals::h_main_wnd, TIMER_MAIN, delay, (TIMERPROC)NULL);
}

// The user is no longer idle
void setUserActive()
{
	globals::manual_user_idle_mode = 0;
	setMainTimer(TIMER_MAIN_DELAY_WHEN_BUSY);
	SetTimer(globals::h_main_wnd, TIMER_IDLE, globals::Prefs.user_idle_mode_delay_ * 60 * 1000, (TIMERPROC)NULL);
	globals::user_is_idle = false;
	log(L"User is active. Source: " + (globals::last_activity_source.empty() ? L"unknown" : globals::last_activity_source));
	communicateWithService(L"userbusy", false);
}

void recordActivity(DWORD tick, const std::wstring& source)
{
	globals::last_keyboard_input_was_ignored = false;
	globals::time_of_last_raw_input = tick;
	globals::last_activity_source = source;
	if (globals::user_is_idle)
	{
		globals::last_input = tick;
		setUserActive();
	}
}

std::wstring rawInput_FormatUsage(USHORT usagePage, USHORT usage)
{
	wchar_t text[40];
	swprintf_s(text, L"usage page 0x%04X, usage 0x%04X", usagePage, usage);
	return text;
}

// The change is given in percent of the 16 bit range, i.e. the same scale as the sensitivity of the detection
std::wstring rawInput_FormatAxisRelativeChange(const std::wstring& axis, int change)
{
	wchar_t text[40];
	swprintf_s(text, L" changed by %.1f%%", change * 100.0 / 65535);
	return axis + text;
}

std::wstring rawInput_GetDevicePath(HANDLE rawInputDevice)
{
	UINT size = 0;
	if (GetRawInputDeviceInfo(rawInputDevice, RIDI_DEVICENAME, nullptr, &size) != 0 || size == 0)
		return L"";
	std::vector<WCHAR> path(size + 1);
	if (GetRawInputDeviceInfo(rawInputDevice, RIDI_DEVICENAME, path.data(), &size) == (UINT)-1)
		return L"";
	return path.data();
}

bool RawInput_GetHidInfo(HANDLE rawInputDevice, RID_DEVICE_INFO_HID& hid)
{
	RID_DEVICE_INFO deviceInfo = { 0 };
	UINT deviceInfoSize = sizeof(deviceInfo);
	deviceInfo.cbSize = sizeof(deviceInfo);
	if (GetRawInputDeviceInfo(rawInputDevice, RIDI_DEVICEINFO, &deviceInfo, &deviceInfoSize) == (UINT)-1
		|| deviceInfo.dwType != RIM_TYPEHID)
		return false;
	hid = deviceInfo.hid;
	return true;
}

// The name of a device node, or "" if it has none
std::wstring rawInput_GetNodeName(DEVINST node)
{
	for (const DEVPROPKEY* key : { &DEVPKEY_Device_FriendlyName, &DEVPKEY_Device_BusReportedDeviceDesc })
	{
		wchar_t text[256] = { 0 };
		ULONG size = sizeof(text) - sizeof(wchar_t);
		DEVPROPTYPE type = 0;
		if (CM_Get_DevNode_PropertyW(node, key, &type, reinterpret_cast<PBYTE>(text), &size, 0) != CR_SUCCESS || type != DEVPROP_TYPE_STRING)
			continue;
		std::wstring name = text;
		name.erase(name.find_last_not_of(L' ') + 1);
		if (!name.empty())
			return name;
	}
	return L"";
}

// Look up the product name which Windows has stored for the device, without opening the device.
// The HID device itself only has a generic name, the product name is on the USB or Bluetooth device above it.
std::wstring rawInput_LookUpProductName(const std::wstring& devicePath, DWORD vendorId)
{
	wchar_t id[MAX_DEVICE_ID_LEN] = { 0 };
	ULONG size = sizeof(id) - sizeof(wchar_t);
	DEVPROPTYPE type = 0;
	DEVINST node = 0;
	if (CM_Get_Device_Interface_PropertyW(devicePath.c_str(), &DEVPKEY_Device_InstanceId, &type, reinterpret_cast<PBYTE>(id), &size, 0) != CR_SUCCESS
		|| CM_Locate_DevNodeW(&node, id, CM_LOCATE_DEVNODE_NORMAL) != CR_SUCCESS)
		return L"";

	wchar_t vid[20];
	swprintf_s(vid, L"VID_%04lX", vendorId);
	std::wstring name;
	DEVINST parent = 0;
	for (int level = 0; level < 6 && CM_Get_Parent(&parent, node, 0) == CR_SUCCESS; ++level)
	{
		node = parent;
		if (CM_Get_Device_IDW(node, id, MAX_DEVICE_ID_LEN, 0) != CR_SUCCESS)
			break;
		std::wstring node_id = id;
		transform(node_id.begin(), node_id.end(), node_id.begin(), ::towupper);

		if (node_id.rfind(L"BTHLE\\DEV_", 0) == 0)
			return rawInput_GetNodeName(node);
		if (node_id.rfind(L"BTHENUM\\{", 0) == 0)
		{
			// The parent of a Bluetooth classic service is the radio, so find the device by the address: ...&<address>_C00000000
			const std::wstring filter = L"BTHENUM\\DEV_" + node_id.substr(node_id.find_last_of(L'&') + 1, 12);
			wchar_t list[1024] = { 0 };
			DEVINST device = 0;
			if (CM_Get_Device_ID_ListW(filter.c_str(), list, _countof(list), CM_GETIDLIST_FILTER_ENUMERATOR) == CR_SUCCESS
				&& list[0] != 0 && CM_Locate_DevNodeW(&device, list, CM_LOCATE_DEVNODE_NORMAL) == CR_SUCCESS)
				return rawInput_GetNodeName(device);
			return L"";
		}
		if (node_id.rfind(L"USB\\", 0) == 0)
		{
			if (node_id.find(vid) == std::wstring::npos)
				break; // reached the hub
			const std::wstring node_name = rawInput_GetNodeName(node);
			if (!node_name.empty())
				name = node_name;
			if (node_id.find(L"&MI_") == std::wstring::npos && node_id.find(L"&IG_") == std::wstring::npos)
				break; // this is the device, not one of its interfaces
		}
	}
	return name;
}

// Getdescription of a device, e.g. Valve "Steam Controller Puck" (VID_28DE PID_1304). The names are left out when not known.
std::wstring rawInput_GetDeviceDescription(const std::wstring& devicePath, DWORD vendorId, DWORD productId)
{
	static const std::unordered_map<DWORD, std::wstring> vendors = {
		{ HID_VENDOR_ID_VALVE, L"Valve" }, { 0x045E, L"Microsoft" }, { 0x046D, L"Logitech" }, { 0x054C, L"Sony" },
		{ 0x057E, L"Nintendo" }, { 0x0F0D, L"Hori" }, { 0x1532, L"Razer" }, { 0x2DC8, L"8BitDo" } };
	static std::unordered_map<std::wstring, std::wstring> products; // Key = device path. Only names that were found

	auto product = products.find(devicePath);
	if (product == products.end())
	{
		const std::wstring name = rawInput_LookUpProductName(devicePath, vendorId);
		if (!name.empty())
			product = products.emplace(devicePath, name).first;
	}
	wchar_t ids[40];
	swprintf_s(ids, L"VID_%04lX PID_%04lX", vendorId, productId);

	std::wstring text;
	auto vendor = vendors.find(vendorId);
	if (vendor != vendors.end())
		text += vendor->second + L" ";
	if (product != products.end())
		text += L"\"" + product->second + L"\" ";
	return text.empty() ? ids : text + L"(" + ids + L")";
}

// The vendor-defined collections which may carry the state of a Steam Controller 2. 
bool rawInput_IsSupportedValveCollection(const RID_DEVICE_INFO_HID& hid)
{
	if (hid.dwVendorId != HID_VENDOR_ID_VALVE || hid.usUsagePage < HID_USAGE_PAGE_VENDOR_FIRST)
		return false;
	if (hid.usUsagePage == HID_USAGE_PAGE_VENDOR_FIRST && hid.usUsage == HID_VALVE_USAGE_PUCK_CONTACTS)
		return false;
	return hid.dwProductId == HID_PRODUCT_ID_TRITON || hid.dwProductId == HID_PRODUCT_ID_TRITON_BLE
		|| hid.dwProductId == HID_PRODUCT_ID_PUCK || hid.dwProductId == HID_PRODUCT_ID_NEREID;
}

void rawInput_AddRegistration(std::vector<RAWINPUTDEVICE>& devices, std::unordered_set<DWORD>& registered, USHORT usagePage, USHORT usage, DWORD flags, HWND hwnd)
{
	DWORD key = ((DWORD)usagePage << 16) | usage;
	if (registered.find(key) != registered.end())
		return;

	RAWINPUTDEVICE device = { 0 };
	device.usUsagePage = usagePage;
	device.usUsage = usage;
	device.dwFlags = flags;
	device.hwndTarget = hwnd;
	devices.push_back(device);
	registered.insert(key);
}

bool rawInput_RegisterDevices(HWND hwnd)
{
	std::vector<RAWINPUTDEVICE> devices;
	std::unordered_set<DWORD> registered;

	rawInput_AddRegistration(devices, registered, HID_USAGE_PAGE_GENERIC, HID_USAGE_GENERIC_MOUSE,
		globals::daemon_is_visible ? RIDEV_INPUTSINK : RIDEV_INPUTSINK | RIDEV_NOLEGACY, hwnd);
	// RIDEV_DEVNOTIFY: the controller cache needs to know when a device handle is no longer valid
	rawInput_AddRegistration(devices, registered, HID_USAGE_PAGE_GENERIC, HID_USAGE_GENERIC_JOYSTICK,
		RIDEV_INPUTSINK | RIDEV_DEVNOTIFY, hwnd);
	rawInput_AddRegistration(devices, registered, HID_USAGE_PAGE_GENERIC, HID_USAGE_GENERIC_GAMEPAD,
		RIDEV_INPUTSINK | RIDEV_DEVNOTIFY, hwnd);
	rawInput_AddRegistration(devices, registered, HID_USAGE_PAGE_GENERIC, HID_USAGE_GENERIC_KEYBOARD,
		globals::daemon_is_visible ? RIDEV_INPUTSINK : RIDEV_INPUTSINK | RIDEV_NOLEGACY, hwnd);
	rawInput_AddRegistration(devices, registered, HID_USAGE_PAGE_GENERIC, HID_USAGE_GENERIC_MULTI_AXIS_CONTROLLER,
		RIDEV_INPUTSINK | RIDEV_DEVNOTIFY, hwnd);

	UINT deviceCount = 0;
	if (GetRawInputDeviceList(nullptr, &deviceCount, sizeof(RAWINPUTDEVICELIST)) == 0 && deviceCount > 0)
	{
		std::vector<RAWINPUTDEVICELIST> rawDevices(deviceCount);
		if (GetRawInputDeviceList(rawDevices.data(), &deviceCount, sizeof(RAWINPUTDEVICELIST)) != (UINT)-1)
		{
			for (UINT i = 0; i < deviceCount; ++i)
			{
				if (rawDevices[i].dwType != RIM_TYPEHID)
					continue;

				RID_DEVICE_INFO_HID hid = { 0 };
				if (!RawInput_GetHidInfo(rawDevices[i].hDevice, hid) || hid.dwVendorId != HID_VENDOR_ID_VALVE)
					continue;

				// Steam Controller 2 exposes active controls through vendor-defined HID collections.
				if (rawInput_IsSupportedValveCollection(hid))
					rawInput_AddRegistration(devices, registered, hid.usUsagePage, hid.usUsage, RIDEV_INPUTSINK | RIDEV_DEVNOTIFY, hwnd);
				else if (registered.find(((DWORD)hid.usUsagePage << 16) | hid.usUsage) == registered.end())
				{
					const std::wstring devicePath = rawInput_GetDevicePath(rawDevices[i].hDevice);
					if (globals::g_logged_devices.insert(L"skipped:" + devicePath).second)
						log(L"Not registering for input from " + rawInput_GetDeviceDescription(devicePath, hid.dwVendorId, hid.dwProductId)
							+ L", " + rawInput_FormatUsage(hid.usUsagePage, hid.usUsage) + L" (not a supported controller collection)");
				}
			}
		}
	}

	if (RegisterRawInputDevices(devices.data(), (UINT)devices.size(), sizeof(devices[0])) == FALSE)
	{
		log(L"Failed to register for Raw Input!");
		return false;
	}
	return true;
}

int rawInput_ReadInt16(const BYTE* data)
{
	short value;
	memcpy(&value, data, sizeof(value));
	return value;
}

// Compare the user-actuated fields of two Steam Controller 2 ("Triton") state reports.
// Buffers start at the report ID byte; packed payload layout per SDL's
// steam/controller_structs.h: seq_num (1 byte), buttons (4 bytes), then triggers,
// sticks and trackpads as consecutive 16-bit values. The sequence number, trackpad
// timestamp and IMU fields change on every packet regardless of user interaction
// and must not count as activity. What changed is returned in trigger, for the log.
bool rawInput_TritonStateChanged(const BYTE* previous, const BYTE* current, bool padsShifted, std::wstring& trigger)
{
	if (memcmp(previous + 2, current + 2, 4) != 0) // buttons bitmask, includes capacitive touch
	{
		DWORD before, after;
		memcpy(&before, previous + 2, sizeof(before));
		memcpy(&after, current + 2, sizeof(after));
		wchar_t text[60];
		swprintf_s(text, L"button or touch sensor changed (mask 0x%08lX)", before ^ after);
		trigger = text;
		return true;
	}
	const int sensitivity = (int)(0.045 * 65535); // same sensitivity as the generic axis detection
	static const DWORD axisOffsets[] = { 6, 8, 10, 12, 14, 16 }; // triggers L/R, sticks LX/LY/RX/RY
	static const wchar_t* axisNames[] = { L"left trigger", L"right trigger", L"left stick X", L"left stick Y", L"right stick X", L"right stick Y" };
	for (DWORD offset : axisOffsets)
	{
		const int change = abs(rawInput_ReadInt16(previous + offset) - rawInput_ReadInt16(current + offset));
		if (change >= sensitivity)
		{
			trigger = rawInput_FormatAxisRelativeChange(axisNames[(offset - 6) / 2], change);
			return true;
		}
	}
	// Trackpads: X, Y, pressure for left then right. The 0x47 report inserts a 16-bit
	// trackpad timestamp before this block.
	const DWORD padBase = padsShifted ? 20 : 18;
	static const wchar_t* padNames[] = { L"left trackpad X", L"left trackpad Y", L"left trackpad pressure",
		L"right trackpad X", L"right trackpad Y", L"right trackpad pressure" };
	for (DWORD offset = padBase; offset < padBase + 12; offset += 2)
	{
		const int change = abs(rawInput_ReadInt16(previous + offset) - rawInput_ReadInt16(current + offset));
		if (change >= sensitivity)
		{
			trigger = rawInput_FormatAxisRelativeChange(padNames[(offset - padBase) / 2], change);
			return true;
		}
	}
	return false;
}

bool rawInput_IsTritonStatusReport(BYTE reportId)
{
	return reportId == 0x43 || reportId == 0x44 || reportId == 0x46 || reportId == 0x79 || reportId == 0x7B;
}

bool rawInput_ValveVendorReportIsUserActivity(ControllerInfo& cache, const RAWHID& hid, std::wstring& trigger)
{
	bool activity = false;
	if (hid.dwSizeHid == 0 || hid.dwCount == 0)
		return false;
	for (DWORD n = 0; n < hid.dwCount; ++n)
	{
		const BYTE* report = hid.bRawData + n * hid.dwSizeHid;
		const BYTE reportId = report[0];
		if (reportId != HID_VALVE_TRITON_STATE && reportId != HID_VALVE_TRITON_STATE_BLE
			&& reportId != HID_VALVE_TRITON_STATE_TIMESTAMP)
		{
			if (!cache.unknown_reports_logged && !rawInput_IsTritonStatusReport(reportId))
				cache.unknown_report_ids.insert(reportId);
			continue; // battery level, wireless status etc - not user input
		}
		const bool padsShifted = (reportId == HID_VALVE_TRITON_STATE_TIMESTAMP);
		const DWORD relevantSize = 1 + (padsShifted ? 31 : 29); // report id + payload up to and including the trackpads
		if (hid.dwSizeHid < relevantSize)
		{
			if (!cache.unknown_reports_logged)
				cache.unknown_report_ids.insert(reportId);
			continue;
		}
		cache.state_report_seen = true;
		if (cache.last_report_size == relevantSize && cache.last_report_id == reportId
			&& rawInput_TritonStateChanged(cache.last_report.data(), report, padsShifted, trigger))
			activity = true;
		memcpy(cache.last_report.data(), report, relevantSize);
		cache.last_report_size = relevantSize;
		cache.last_report_id = reportId;
	}
	return activity;
}

// Log, only once per device, a Valve collection controller that sends reports which cannot be interpreted, i.e. needs new code
void rawInput_LogUnknownValveReports(ControllerInfo& cache, DWORD reportSize, DWORD tick_now)
{
	if (cache.state_report_seen || cache.unknown_reports_logged || cache.unknown_report_ids.empty())
		return;
	if (cache.unknown_reports_since == 0)
		cache.unknown_reports_since = tick_now;
	// allow some time for a known state report to arrive
	if (tick_now - cache.unknown_reports_since < UNKNOWN_REPORTS_LOG_DELAY)
		return;
	cache.unknown_reports_logged = true;
	if (!globals::g_logged_devices.insert(L"reports:" + cache.device_path).second)
		return;
	std::wstring ids;
	size_t count = 0;
	for (BYTE id : cache.unknown_report_ids)
	{
		if (count++ == 16) // more than this means that the first byte is not a report ID
		{
			ids += L", ...";
			break;
		}
		wchar_t text[10];
		swprintf_s(text, L"0x%02X", id);
		ids += (ids.empty() ? L"" : L", ") + std::wstring(text);
	}
	log(L"Controller " + cache.name + L" only sends unknown reports, so its input is not detected. Report IDs: " + ids
		+ L", report size: " + std::to_wstring(reportSize) + L" bytes");
}

// A controller was used. Logs at intervals that it keeps the user active, and what triggered it.
void rawInput_SetControllerActivity(const ControllerInfo& cache, DWORD tick_now, const std::wstring& trigger)
{
	const bool was_idle = globals::user_is_idle;
	recordActivity(tick_now, L"controller " + cache.name + L", " + trigger);
	if (was_idle)
		return; // the wake has been logged

	const DWORD key = (cache.vendor_id << 16) | (cache.product_id & 0xFFFF);
	auto it = globals::g_controller_active_logged.find(key);
	if (it != globals::g_controller_active_logged.end() && tick_now - it->second < CONTROLLER_ACTIVE_LOG_INTERVAL)
		return;
	globals::g_controller_active_logged[key] = tick_now;
	log(L"Controller " + cache.name + L" is keeping the user active: " + trigger);
}

bool rawInput_AddToCache(const std::wstring& devicePath, HANDLE rawInputDevice) {
	ControllerInfo info;
	info.device_path = devicePath;
	std::wstring description;
	RID_DEVICE_INFO_HID hid = { 0 };
	if (RawInput_GetHidInfo(rawInputDevice, hid))
	{
		info.vendor_id = hid.dwVendorId;
		info.product_id = hid.dwProductId;
		info.usage_page = hid.usUsagePage;
		info.usage = hid.usUsage;
		info.name = rawInput_GetDeviceDescription(devicePath, info.vendor_id, info.product_id);
		description = info.name + L", " + rawInput_FormatUsage(info.usage_page, info.usage);
	}
	else
	{
		const DWORD error = GetLastError();
		info.name = L"(unidentified)";
		description = L"unidentified device (GetRawInputDeviceInfo failed, error " + std::to_wstring(error) + L")";
	}
	// Raw Input is registered per usage page/usage, so the registration of Valve's vendor-defined collections also
	// delivers opaque data from unrelated devices (RGB keyboards, headsets etc), which must not count as activity
	if (info.usage_page >= HID_USAGE_PAGE_VENDOR_FIRST && info.vendor_id != HID_VENDOR_ID_VALVE)
	{
		info.ignored = true;
		globals::g_device_cache[rawInputDevice] = std::move(info);
		if (globals::g_logged_devices.insert(devicePath).second)
			log(L"Ignoring input from vendor-defined device " + description);
		return true;
	}
	description += info.isValveVendorCollection() ? L", Valve vendor path" : L", generic path";

	HIDP_CAPS caps = { 0 };
	SetLastError(ERROR_SUCCESS);
	UINT size = 0;
	UINT result = GetRawInputDeviceInfo(rawInputDevice, RIDI_PREPARSEDDATA, nullptr, &size);
	if (result != (UINT)-1 && size > 0)
	{
		info.preparsed_data.resize(size);
		result = GetRawInputDeviceInfo(rawInputDevice, RIDI_PREPARSEDDATA, info.preparsed_data.data(), &size);
	}
	if (result == (UINT)-1 || size == 0)
	{
		const DWORD error = GetLastError();
		description += L", no caps (GetRawInputDeviceInfo failed, error " + std::to_wstring(error) + L")";
		info.preparsed_data.clear();
	}
	else if (HidP_GetCaps(info.ppd(), &caps) != HIDP_STATUS_SUCCESS)
	{
		description += L", no caps (HidP_GetCaps failed)";
		info.preparsed_data.clear();
	}
	else
	{
		description += L", " + std::to_wstring(caps.NumberInputButtonCaps) + L" button caps, "
			+ std::to_wstring(caps.NumberInputValueCaps) + L" value caps, input report "
			+ std::to_wstring(caps.InputReportByteLength) + L" bytes";

		USHORT length = caps.NumberInputButtonCaps;
		info.button_caps.resize(length);
		if (length > 0 && HidP_GetButtonCaps(HidP_Input, info.button_caps.data(), &length, info.ppd()) == HIDP_STATUS_SUCCESS)
		{
			const ULONG usageLength = info.button_caps[0].Range.UsageMax - info.button_caps[0].Range.UsageMin + 1;
			info.usages.resize(usageLength);
		}
		length = caps.NumberInputValueCaps;
		info.value_caps.resize(length);
		if (length > 0 && HidP_GetValueCaps(HidP_Input, info.value_caps.data(), &length, info.ppd()) == HIDP_STATUS_SUCCESS)
			info.value_caps.resize(length);
		else
			info.value_caps.clear();
		info.axis_value.assign(info.value_caps.size(), -1);
	}

	// A device without caps is cached too, so that it is not queried on every input
	globals::g_device_cache[rawInputDevice] = std::move(info);
	if (globals::g_logged_devices.insert(devicePath).second)
		log(L"Controller detected: " + description);
	return true;
}

void rawInput_ClearCache() {
	globals::g_device_cache.clear();
}
