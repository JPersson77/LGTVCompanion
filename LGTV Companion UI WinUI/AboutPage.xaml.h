#pragma once
#include "AboutPage.g.h"

namespace winrt::LGTVCompanionUI::implementation
{
	struct AboutPage : AboutPageT<AboutPage>
	{
		AboutPage();

		void OnCheckUpdatesClick(Windows::Foundation::IInspectable const&, Microsoft::UI::Xaml::RoutedEventArgs const&);
		void OnDiscordClick(Windows::Foundation::IInspectable const&, Microsoft::UI::Xaml::RoutedEventArgs const&);
		fire_and_forget OnDonateClick(Windows::Foundation::IInspectable const&, Microsoft::UI::Xaml::RoutedEventArgs const&);
	};
}

namespace winrt::LGTVCompanionUI::factory_implementation
{
	struct AboutPage : AboutPageT<AboutPage, implementation::AboutPage>
	{
	};
}
