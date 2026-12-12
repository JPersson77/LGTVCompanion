#pragma once
#include "LogsPage.g.h"

namespace winrt::LGTVCompanionUI::implementation
{
	struct LogsPage : LogsPageT<LogsPage>
	{
		LogsPage();

		void OnSelectionChanged(Windows::Foundation::IInspectable const&, Microsoft::UI::Xaml::Controls::SelectionChangedEventArgs const&);
		fire_and_forget OnHelpClick(Windows::Foundation::IInspectable const&, Microsoft::UI::Xaml::RoutedEventArgs const&);
		void OnRefreshClick(Windows::Foundation::IInspectable const&, Microsoft::UI::Xaml::RoutedEventArgs const&);
		void OnOpenClick(Windows::Foundation::IInspectable const&, Microsoft::UI::Xaml::RoutedEventArgs const&);
		fire_and_forget OnClearClick(Windows::Foundation::IInspectable const&, Microsoft::UI::Xaml::RoutedEventArgs const&);

	private:
		void Load();
		void Commit();
		bool loading_ = true;
		// Reads the end of the log file. follow: scroll to the end only when the user was already there
		// (an automatic refresh); otherwise always.
		void LoadLog(bool follow = false);
		void LoadDaemon(bool follow);		// what the daemon shows in its own window
		void OnTimer();						// every second: the daemon, and the log file when it changed
		Microsoft::UI::Xaml::DispatcherTimer timer_{ nullptr };
		std::wstring daemon_log_;
		ULONGLONG log_stamp_ = 0;			// last write time and size of the log file when it was read
		ULONGLONG log_size_ = 0;
	};
}

namespace winrt::LGTVCompanionUI::factory_implementation
{
	struct LogsPage : LogsPageT<LogsPage, implementation::LogsPage>
	{
	};
}
