#pragma once
#include "MainWindow.g.h"

namespace winrt::LGTVCompanionUI::implementation
{
	struct MainWindow : MainWindowT<MainWindow>
	{
		MainWindow();

		void OnPaneToggleRequested(Microsoft::UI::Xaml::Controls::TitleBar const&, Windows::Foundation::IInspectable const&);
		void OnBackRequested(Microsoft::UI::Xaml::Controls::TitleBar const&, Windows::Foundation::IInspectable const&);
		void OnSelectionChanged(Microsoft::UI::Xaml::Controls::NavigationView const&, Microsoft::UI::Xaml::Controls::NavigationViewSelectionChangedEventArgs const&);
		void OnItemInvoked(Microsoft::UI::Xaml::Controls::NavigationView const&, Microsoft::UI::Xaml::Controls::NavigationViewItemInvokedEventArgs const&);
		fire_and_forget OnApplyClick(Windows::Foundation::IInspectable const&, Microsoft::UI::Xaml::RoutedEventArgs const&);
		fire_and_forget OnDiscardClick(Windows::Foundation::IInspectable const&, Microsoft::UI::Xaml::RoutedEventArgs const&);
		void OnUpdateClick(Windows::Foundation::IInspectable const&, Microsoft::UI::Xaml::RoutedEventArgs const&);
		void OnUpdateBarCloseClick(Windows::Foundation::IInspectable const&, Microsoft::UI::Xaml::RoutedEventArgs const&);

	private:
		void Navigate(std::wstring const& page, int parameter, bool reload = false);
		void ReloadCurrentPage();
		void UpdateChangesBar();
		void SaveWindowState();
		Windows::Foundation::IAsyncOperation<bool> ApplyAsync();
		fire_and_forget CheckVersionAsync();
		fire_and_forget OnClosing(Microsoft::UI::Windowing::AppWindow const&, Microsoft::UI::Windowing::AppWindowClosingEventArgs const&);
		static LRESULT CALLBACK SubclassProc(HWND, UINT, WPARAM, LPARAM, UINT_PTR, DWORD_PTR);

		std::wstring current_page_;
		int current_parameter_ = -1;
		bool applying_ = false;
		bool selecting_ = false;
		bool close_confirmed_ = false;
		UINT close_message_ = 0;
	};
}

namespace winrt::LGTVCompanionUI::factory_implementation
{
	struct MainWindow : MainWindowT<MainWindow, implementation::MainWindow>
	{
	};
}
