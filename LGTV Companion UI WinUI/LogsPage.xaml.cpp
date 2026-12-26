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

		// The list shows the levels from least to most detail: Off, Errors only, Warnings and errors, Info, Debug.
		// The saved values (LOG_LEVEL_*) are Off 0, Info 1, Warning 2, Error 3, Debug 4. The mapping is its own inverse.
		constexpr int LEVEL_ORDER[] = { 0, 3, 2, 1, 4 };

		std::wstring logPath()
		{
			return tools::widen(AppState::Get().prefs.data_path_) + LOG_FILE;
		}

		// The scroll viewer inside a text box, once its template is applied
		ScrollViewer innerScrollViewer(DependencyObject const& element)
		{
			int count = Media::VisualTreeHelper::GetChildrenCount(element);
			for (int i = 0; i < count; i++)
			{
				DependencyObject child = Media::VisualTreeHelper::GetChild(element, i);
				if (auto viewer = child.try_as<ScrollViewer>())
					return viewer;
				if (auto found = innerScrollViewer(child))
					return found;
			}
			return nullptr;
		}
		bool isAtEnd(TextBox const& box)
		{
			ScrollViewer viewer = innerScrollViewer(box);
			return !viewer || viewer.VerticalOffset() >= viewer.ScrollableHeight() - 2;
		}
		// Shows the end of the text, once the new text is laid out. Before the text box is on screen
		// it waits for it to load.
		void scrollToEnd(TextBox const& box)
		{
			auto scroll = [](TextBox const& target)
			{
				target.DispatcherQueue().TryEnqueue(Microsoft::UI::Dispatching::DispatcherQueuePriority::Low, [target]()
				{
					if (ScrollViewer viewer = innerScrollViewer(target))
						viewer.ChangeView(nullptr, viewer.ExtentHeight(), nullptr, true);
				});
			};
			if (box.IsLoaded())
			{
				scroll(box);
				return;
			}
			auto token = std::make_shared<event_token>();
			*token = box.Loaded([scroll, token](IInspectable const& sender, RoutedEventArgs const&)
			{
				TextBox target = sender.as<TextBox>();
				target.Loaded(*token);
				scroll(target);
			});
		}
		// Last write time and size of a file, 0 when it does not exist
		void fileStamp(std::wstring const& path, ULONGLONG& stamp, ULONGLONG& size)
		{
			WIN32_FILE_ATTRIBUTE_DATA data{};
			if (!GetFileAttributesEx(path.c_str(), GetFileExInfoStandard, &data))
			{
				stamp = size = 0;
				return;
			}
			stamp = ((ULONGLONG)data.ftLastWriteTime.dwHighDateTime << 32) | data.ftLastWriteTime.dwLowDateTime;
			size = ((ULONGLONG)data.nFileSizeHigh << 32) | data.nFileSizeLow;
		}
	}

	LogsPage::LogsPage()
	{
		InitializeComponent();
		Load();

		LoadDaemon(false);
		// the log and the daemon refresh by themselves while the page is open
		timer_ = DispatcherTimer();
		timer_.Interval(std::chrono::seconds(1));
		timer_.Tick([this](IInspectable const&, IInspectable const&) { OnTimer(); });
		timer_.Start();
		Unloaded([this](IInspectable const&, RoutedEventArgs const&) { timer_.Stop(); });
	}
	void LogsPage::OnTimer()
	{
		ULONGLONG stamp = 0, size = 0;
		fileStamp(logPath(), stamp, size);
		if (stamp != log_stamp_ || size != log_size_)
			LoadLog(true);
		LoadDaemon(true);
	}
	void LogsPage::LoadDaemon(bool follow)
	{
		ServiceClient::DaemonStatus status = ServiceClient::ReadDaemon();
		DaemonStateText().Text(status.running ? L"Running in your Windows session." : L"Not running. User idle mode, multi-monitor and remote streaming need it.");
		DaemonIdlePanel().Visibility(AppState::Get().prefs.user_idle_mode_ ? Visibility::Visible : Visibility::Collapsed);
		DaemonIdleText().Text(status.running && !status.idle_seconds.empty() ? hstring(status.idle_seconds) : hstring(L"-"));
		if (status.log == daemon_log_)
			return;
		daemon_log_ = status.log;
		std::wstring text = status.log;
		text.erase(std::remove(text.begin(), text.end(), L'\n'), text.end());	// the text box wants \r as line break
		bool at_end = !follow || isAtEnd(DaemonLogText());
		DaemonLogText().Text(text);
		if (at_end)
			scrollToEnd(DaemonLogText());
	}
	void LogsPage::Load()
	{
		loading_ = true;
		LevelCombo().SelectedIndex(LEVEL_ORDER[std::clamp(AppState::Get().prefs.log_level_, 0, 4)]);
		LogPathText().Text(logPath());
		loading_ = false;
		LoadLog();
	}
	void LogsPage::LoadLog(bool follow)
	{
		fileStamp(logPath(), log_stamp_, log_size_);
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
		if (content.rfind("\xEF\xBB\xBF", 0) == 0)
			content.erase(0, 3);	// a byte order mark leaves the text box blank
		std::wstring text = tools::widen(content);
		// the text box wants \r as line break
		text.erase(std::remove(text.begin(), text.end(), L'\n'), text.end());
		bool at_end = !follow || isAtEnd(LogText());
		LogText().Text(text);
		if (at_end)
			scrollToEnd(LogText());
	}
	void LogsPage::Commit()
	{
		if (loading_)
			return;
		AppState& state = AppState::Get();
		bool changed = false;
		if (LevelCombo().SelectedIndex() >= 0)
			helpers::Set(state.prefs.log_level_, LEVEL_ORDER[std::clamp(LevelCombo().SelectedIndex(), 0, 4)], changed);
		if (changed)
			state.MarkDirty();
	}
	void LogsPage::OnSelectionChanged(IInspectable const&, SelectionChangedEventArgs const&) { Commit(); }
	void LogsPage::OnOpenClick(IInspectable const&, RoutedEventArgs const&)
	{
		std::wstring folder = tools::widen(AppState::Get().prefs.data_path_);
		ShellExecute(NULL, L"open", logPath().c_str(), NULL, folder.c_str(), SW_SHOW);
	}
	fire_and_forget LogsPage::OnClearClick(IInspectable const&, RoutedEventArgs const&)
	{
		auto strong = get_strong();
		if (!(co_await dialogs::ConfirmAsync(XamlRoot(), L"Clear the log?", hstring(L"All entries in " + logPath() + L" will be deleted."), L"Clear", L"Cancel")))
			co_return;
		if (!ServiceClient::Get().ClearLog())
		{
			co_await dialogs::MessageAsync(XamlRoot(), L"Couldn't clear the log", L"The LGTV Companion service didn't respond. It may be stopped.");
			co_return;
		}
		Sleep(200);	// give the service a moment to clear the file
		LoadLog();
	}
	void LogsPage::OnDaemonLogSizeChanged(IInspectable const&, SizeChangedEventArgs const& args)
	{
		if (args.PreviousSize().Height == 0 && args.NewSize().Height > 0)
			scrollToEnd(DaemonLogText());
	}
	void LogsPage::OnHelpClick(IInspectable const& sender, RoutedEventArgs const&)
	{
		helpers::ShowHelp(sender, L"Logs", strings::HelpLogging);
	}
}
