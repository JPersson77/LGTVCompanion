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
		void LoadLog();
	};
}

namespace winrt::LGTVCompanionUI::factory_implementation
{
	struct LogsPage : LogsPageT<LogsPage, implementation::LogsPage>
	{
	};
}
