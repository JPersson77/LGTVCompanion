#pragma once
#include "RemoteStreamingPage.g.h"

namespace winrt::LGTVCompanionUI::implementation
{
	struct RemoteStreamingPage : RemoteStreamingPageT<RemoteStreamingPage>
	{
		RemoteStreamingPage();

		void OnToggled(Windows::Foundation::IInspectable const&, Microsoft::UI::Xaml::RoutedEventArgs const&);
		void OnSelectionChanged(Windows::Foundation::IInspectable const&, Microsoft::UI::Xaml::Controls::SelectionChangedEventArgs const&);
		fire_and_forget OnHelpClick(Windows::Foundation::IInspectable const&, Microsoft::UI::Xaml::RoutedEventArgs const&);

	private:
		void Load();
		void Commit();
		bool loading_ = true;
	};
}

namespace winrt::LGTVCompanionUI::factory_implementation
{
	struct RemoteStreamingPage : RemoteStreamingPageT<RemoteStreamingPage, implementation::RemoteStreamingPage>
	{
	};
}
