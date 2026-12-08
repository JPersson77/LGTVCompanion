#pragma once
#include <memory>
#include <string>

class IpcClient2;

// Command line argument that opens the update check of the configuration UI
constexpr wchar_t SHOW_UPDATES_COMMAND[] = L"-updates";

// All communication with the LGTV Companion service and daemon goes through this class.
class ServiceClient
{
public:
	enum class RestartResult { Ok, NotInstalled, Failed, TimedOut };

	static ServiceClient& Get();

	bool PowerOn(std::string const& device_id);
	bool PowerOff(std::string const& device_id);
	bool ClearLog();
	bool SendCommandLine(std::wstring const& command_line);

	// Blocking. Call from a background thread.
	RestartResult RestartService();
	void RestartDaemon();

	// Messages to a running daemon or UI. Each returns true when a recipient was found.
	static bool MessageDaemonIdle(std::wstring const& command_line);
	static bool ForwardToRunningInstance(std::wstring const& command_line);
	static void PrepareForUninstall();
	// Opens the update check in a running WinUI configuration UI. False when there is none.
	static bool ShowUpdatesInRunningInstance();

private:
	ServiceClient();
	bool Send(std::wstring const& message);
	std::shared_ptr<IpcClient2> pipe_;
};
