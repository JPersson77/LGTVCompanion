#include "pch.h"
#include "LogsPage.xaml.h"
#if __has_include("LogsPage.g.cpp")
#include "LogsPage.g.cpp"
#endif

#include "AppState.h"
#include "Dialogs.h"
#include "Helpers.h"
#include "ServiceClient.h"
#include "Strings.h"
#include "../Common/tools.h"

using namespace winrt;
using namespace winrt::Windows::Foundation;
using namespace winrt::Microsoft::UI::Xaml;
using namespace winrt::Microsoft::UI::Xaml::Controls;

namespace winrt::LGTVCompanionUI::implementation
{
	namespace
	{
		constexpr size_t LOG_TAIL_BYTES = 256 * 1024;	// the end of the log is what matters

		std::wstring logPath()
		{
			return tools::widen(AppState::Get().prefs.data_path_) + LOG_FILE;
		}
	}

	LogsPage::LogsPage()
	{
		InitializeComponent();
		Load();

		LoadDaemon();
		daemon_timer_ = DispatcherTimer();
		daemon_timer_.Interval(std::chrono::seconds(1));
		daemon_timer_.Tick([this](IInspectable const&, IInspectable const&) { LoadDaemon(); });
		daemon_timer_.Start();
		Unloaded([this](IInspectable const&, RoutedEventArgs const&) { daemon_timer_.Stop(); });
	}
	void LogsPage::LoadDaemon()
	{
		ServiceClient::DaemonStatus status = ServiceClient::ReadDaemon();
		DaemonStateText().Text(status.running ? L"Running" : L"Not running");
		DaemonIdleText().Text(status.running && !status.idle_seconds.empty() ? hstring(status.idle_seconds) : hstring(L"-"));
		if (status.log == daemon_log_)
			return;
		daemon_log_ = status.log;
		std::wstring text = status.log;
		text.erase(std::remove(text.begin(), text.end(), L'\n'), text.end());	// the text box wants \r as line break
		DaemonLogText().Text(text);
		DaemonLogText().Select((int32_t)text.size(), 0);
	}
	void LogsPage::Load()
	{
		loading_ = true;
		LevelCombo().SelectedIndex(std::clamp(AppState::Get().prefs.log_level_, 0, 4));
		LogPathText().Text(logPath());
		loading_ = false;
		LoadLog();
	}
	void LogsPage::LoadLog()
	{
		std::string content;
		HANDLE file = CreateFile(logPath().c_str(), GENERIC_READ, FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE, NULL, OPEN_EXISTING, FILE_ATTRIBUTE_NORMAL, NULL);
		if (file != INVALID_HANDLE_VALUE)
		{
			LARGE_INTEGER size{};
			GetFileSizeEx(file, &size);
			if ((size_t)size.QuadPart > LOG_TAIL_BYTES)
			{
				LARGE_INTEGER start{};
				start.QuadPart = size.QuadPart - (LONGLONG)LOG_TAIL_BYTES;
				SetFilePointerEx(file, start, NULL, FILE_BEGIN);
			}
			char buffer[8192];
			DWORD read = 0;
			while (ReadFile(file, buffer, sizeof(buffer), &read, NULL) && read > 0)
				content.append(buffer, read);
			CloseHandle(file);
			if ((size_t)size.QuadPart > LOG_TAIL_BYTES)
				content.erase(0, content.find('\n') + 1);	// drop the cut first line
		}
		std::wstring text = tools::widen(content);
		// the text box wants \r as line break
		text.erase(std::remove(text.begin(), text.end(), L'\n'), text.end());
		LogText().Text(text);
		LogText().Select((int32_t)text.size(), 0);
	}
	void LogsPage::Commit()
	{
		if (loading_)
			return;
		AppState& state = AppState::Get();
		bool changed = false;
		if (LevelCombo().SelectedIndex() >= 0)
			helpers::Set(state.prefs.log_level_, LevelCombo().SelectedIndex(), changed);
		if (changed)
			state.MarkDirty();
	}
	void LogsPage::OnSelectionChanged(IInspectable const&, SelectionChangedEventArgs const&) { Commit(); }
	void LogsPage::OnRefreshClick(IInspectable const&, RoutedEventArgs const&)
	{
		LoadLog();
	}
	void LogsPage::OnOpenClick(IInspectable const&, RoutedEventArgs const&)
	{
		std::wstring folder = tools::widen(AppState::Get().prefs.data_path_);
		ShellExecute(NULL, L"open", logPath().c_str(), NULL, folder.c_str(), SW_SHOW);
	}
	fire_and_forget LogsPage::OnClearClick(IInspectable const&, RoutedEventArgs const&)
	{
		auto strong = get_strong();
		if (!(co_await dialogs::ConfirmAsync(XamlRoot(), L"Clear log?", hstring(L"Do you want to clear the log?\n\n" + logPath()), L"Clear", L"Cancel")))
			co_return;
		if (!ServiceClient::Get().ClearLog())
		{
			co_await dialogs::MessageAsync(XamlRoot(), L"Error", L"Failed to connect to named pipe. Service may be stopped.");
			co_return;
		}
		Sleep(200);	// give the service a moment to clear the file
		LoadLog();
	}
	fire_and_forget LogsPage::OnHelpClick(IInspectable const&, RoutedEventArgs const&)
	{
		auto strong = get_strong();
		co_await dialogs::MessageAsync(XamlRoot(), L"Logging", strings::HelpLogging);
	}
}
