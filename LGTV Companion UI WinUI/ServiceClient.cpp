#include "pch.h"
#include "ServiceClient.h"
#include "Helpers.h"
#include "../Common/common_app_define.h"
#include "../Common/ipc_v2.h"
#include "../Common/tools.h"

namespace
{
	constexpr wchar_t SERVICE_NAME[] = L"LGTVsvc";
	constexpr DWORD SERVICE_STOP_TIMEOUT_MS = 30000;

	void ipcCallback(std::wstring, LPVOID) {}	// the service does not send anything the UI uses

	HWND findDaemonWindow()
	{
		std::wstring title = APPNAME; title += L" Daemon v"; title += APP_VERSION;
		return FindWindow(NULL, title.c_str());
	}
	HWND findUiWindow()
	{
		return FindWindow(NULL, helpers::WindowTitle().c_str());
	}
	// The daemon has no way yet to send its state over the pipe, so it is read from the
	// controls of its (usually hidden) window. These are the ids in its resource.h.
	constexpr int DAEMON_LOG_CONTROL = 1001;	// IDC_EDIT
	constexpr int DAEMON_IDLE_CONTROL = 1004;	// IDC_EDIT3
	std::wstring readWindowText(HWND window)
	{
		DWORD_PTR length = 0;
		if (!window || !SendMessageTimeout(window, WM_GETTEXTLENGTH, 0, 0, SMTO_ABORTIFHUNG, 300, &length) || length == 0)
			return {};
		std::wstring text(length + 1, L'\0');
		DWORD_PTR copied = 0;
		if (!SendMessageTimeout(window, WM_GETTEXT, text.size(), (LPARAM)text.data(), SMTO_ABORTIFHUNG, 300, &copied))
			return {};
		text.resize(std::min<size_t>(copied, length));
		return text;
	}
}

ServiceClient::ServiceClient()
{
	pipe_ = std::make_shared<IpcClient2>(PIPENAME, ipcCallback, (LPVOID)NULL);
}
ServiceClient& ServiceClient::Get()
{
	static ServiceClient client;
	return client;
}
bool ServiceClient::Send(std::wstring const& message)
{
	// the pipe connects in the background; allow it one second
	for (int waited = 0; waited < 1000; waited += 25)
	{
		if (pipe_->send(message))
			return true;
		Sleep(25);
	}
	return false;
}
bool ServiceClient::PowerOn(std::string const& device_id)
{
	return Send(L"-poweron " + tools::widen(device_id));
}
bool ServiceClient::PowerOff(std::string const& device_id)
{
	return Send(L"-poweroff " + tools::widen(device_id));
}
bool ServiceClient::ClearLog()
{
	return Send(L"-clearlog");
}
bool ServiceClient::SendCommandLine(std::wstring const& command_line)
{
	return Send(command_line);
}
ServiceClient::RestartResult ServiceClient::RestartService()
{
	SC_HANDLE manager = OpenSCManager(NULL, NULL, SC_MANAGER_CONNECT);
	if (!manager)
		return RestartResult::Failed;
	SC_HANDLE service = OpenService(manager, SERVICE_NAME, SERVICE_QUERY_STATUS | SERVICE_STOP | SERVICE_START);
	if (!service)
	{
		CloseServiceHandle(manager);
		return RestartResult::NotInstalled;
	}
	RestartResult result = RestartResult::Ok;
	SERVICE_STATUS_PROCESS status{};
	DWORD needed = 0;
	auto query = [&]() { return QueryServiceStatusEx(service, SC_STATUS_PROCESS_INFO, (LPBYTE)&status, sizeof(status), &needed) != 0; };

	if (query() && status.dwCurrentState != SERVICE_STOPPED)
	{
		SERVICE_STATUS unused{};
		ControlService(service, SERVICE_CONTROL_STOP, &unused);
		DWORD waited = 0;
		while (query() && status.dwCurrentState != SERVICE_STOPPED)
		{
			if (waited >= SERVICE_STOP_TIMEOUT_MS)
			{
				result = RestartResult::TimedOut;
				break;
			}
			Sleep(100);
			waited += 100;
		}
	}
	if (result == RestartResult::Ok && !StartService(service, 0, NULL) && GetLastError() != ERROR_SERVICE_ALREADY_RUNNING)
		result = RestartResult::Failed;

	CloseServiceHandle(service);
	CloseServiceHandle(manager);
	return result;
}
void ServiceClient::RestartDaemon()
{
	if (HWND daemon = findDaemonWindow())
	{
		PostMessage(daemon, RegisterWindowMessage(CUSTOM_MESSAGE_RESTART), NULL, NULL);
		return;
	}
	std::wstring folder = helpers::InstallFolder();
	std::wstring exe = folder + L"LGTVdaemon.exe";
	ShellExecute(NULL, L"open", exe.c_str(), L"-restart", folder.c_str(), SW_HIDE);
}
bool ServiceClient::MessageDaemonIdle(std::wstring const& command_line)
{
	std::wstring lower = tools::tolower(command_line);
	bool idle = lower.find(L"-idle") != std::wstring::npos;
	bool busy = lower.find(L"-unidle") != std::wstring::npos;
	if (idle == busy)
		return false;
	HWND daemon = findDaemonWindow();
	if (!daemon)
		return false;
	PostMessage(daemon, RegisterWindowMessage(idle ? CUSTOM_MESSAGE_IDLE : CUSTOM_MESSAGE_UNIDLE), NULL, NULL);
	return true;
}
bool ServiceClient::ForwardToRunningInstance(std::wstring const& command_line)
{
	COPYDATASTRUCT cds{};
	cds.dwData = NOTIFY_NEW_COMMANDLINE;
	HWND target = NULL;
	if (command_line.empty())
		target = findUiWindow();	// just bring the running UI to the front
	else
	{
		cds.cbData = (DWORD)((command_line.size() + 1) * sizeof(wchar_t));
		cds.lpData = (PVOID)command_line.c_str();
		target = findDaemonWindow();
		if (!target)
			target = findUiWindow();
	}
	if (!target)
		return false;
	SendMessage(target, WM_COPYDATA, NULL, (LPARAM)&cds);
	return true;
}
bool ServiceClient::ShowUpdatesInRunningInstance()
{
	HWND target = findUiWindow();
	wchar_t name[64]{};
	// the Win32 configuration UI has the same title and would pass the text on to the service
	if (!target || !GetClassName(target, name, 64) || std::wstring(name) != L"WinUIDesktopWin32WindowClass")
		return false;
	std::wstring command = SHOW_UPDATES_COMMAND;
	COPYDATASTRUCT cds{};
	cds.dwData = NOTIFY_NEW_COMMANDLINE;
	cds.cbData = (DWORD)((command.size() + 1) * sizeof(wchar_t));
	cds.lpData = (PVOID)command.c_str();
	SendMessage(target, WM_COPYDATA, NULL, (LPARAM)&cds);
	return true;
}
ServiceClient::DaemonStatus ServiceClient::ReadDaemon()
{
	DaemonStatus status;
	HWND daemon = findDaemonWindow();
	if (!daemon)
		return status;
	status.running = true;
	status.log = readWindowText(GetDlgItem(daemon, DAEMON_LOG_CONTROL));
	status.idle_seconds = readWindowText(GetDlgItem(daemon, DAEMON_IDLE_CONTROL));
	return status;
}
void ServiceClient::PrepareForUninstall()
{
	PostMessage(HWND_BROADCAST, RegisterWindowMessage(CUSTOM_MESSAGE_CLOSE), NULL, NULL);
	PostMessage(HWND_BROADCAST, RegisterWindowMessage(CUSTOM_MESSAGE_UPD_CLOSE), NULL, 1);
	PostMessage(HWND_BROADCAST, RegisterWindowMessage(CUSTOM_MESSAGE_LGTVC_CLOSE), NULL, NULL);
}
