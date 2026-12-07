#include "pch.h"
#include "App.xaml.h"
#include "MainWindow.xaml.h"
#include "AppState.h"
#include "ServiceClient.h"

using namespace winrt;
using namespace winrt::Microsoft::UI::Xaml;

namespace winrt::LGTVCompanionUI::implementation
{
	App::App()
	{
#if defined _DEBUG && !defined DISABLE_XAML_GENERATED_BREAK_ON_UNHANDLED_EXCEPTION
		UnhandledException([](IInspectable const&, UnhandledExceptionEventArgs const& e)
		{
			if (IsDebuggerPresent())
			{
				auto message = e.Message();
				__debugbreak();
			}
		});
#endif
	}
	void App::OnLaunched(LaunchActivatedEventArgs const&)
	{
		window_ = make<MainWindow>();
		window_.Activate();
	}
}

// The exe is also the command line interface: with arguments it forwards them and exits without showing a window.
int WINAPI wWinMain(HINSTANCE, HINSTANCE, PWSTR lpCmdLine, int)
{
	std::wstring command_line = lpCmdLine ? lpCmdLine : L"";

	if (command_line == L"-prepare_for_uninstall")
	{
		ServiceClient::PrepareForUninstall();
		return 0;
	}
	if (ServiceClient::MessageDaemonIdle(command_line))
		return 0;
	// started from the "new version" notification: show the update check, here or in the running UI
	bool show_updates = command_line == SHOW_UPDATES_COMMAND;
	if (show_updates)
	{
		if (ServiceClient::ShowUpdatesInRunningInstance())
			return 0;
		command_line.clear();
	}
	else if (ServiceClient::ForwardToRunningInstance(command_line))
		return 0;

	AppState& state = AppState::Get();
	if (!state.prefs.isInitialised())
	{
		MessageBox(NULL, L"Error when reading the configuration file.\n\nApplication terminated!", APPNAME, MB_OK | MB_ICONERROR);
		return 0;
	}
	// the topology option needs at least one device matched to a display
	bool matched = false;
	for (auto const& device : state.prefs.devices_)
		if (!device.uniqueDeviceKey.empty())
			matched = true;
	if (!matched)
		state.prefs.topology_support_ = false;

	state.pendingUpdateCheck = show_updates;

	WSADATA wsa{};
	WSAStartup(MAKEWORD(2, 2), &wsa);

	if (!state.prefs.devices_.empty() && !command_line.empty())
	{
		if (!ServiceClient::Get().SendCommandLine(command_line))
			MessageBox(NULL, L"Failed to connect to named pipe. Service may be stopped.", APPNAME, MB_OK | MB_ICONEXCLAMATION);
		return 0;
	}

	winrt::init_apartment(winrt::apartment_type::single_threaded);
	Application::Start([](auto&&) { make<winrt::LGTVCompanionUI::implementation::App>(); });
	return 0;
}
