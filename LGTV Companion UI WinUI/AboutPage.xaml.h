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
		fire_and_forget OnContributorsExpanding(Microsoft::UI::Xaml::Controls::Expander const&, Microsoft::UI::Xaml::Controls::ExpanderExpandingEventArgs const&);

		fire_and_forget OnUpdateClick(Windows::Foundation::IInspectable const&, Microsoft::UI::Xaml::RoutedEventArgs const&);

	private:
		fire_and_forget CheckForUpdateAsync();
		void ShowUpdateStatus(hstring const& text, bool busy);

		bool update_busy_ = false;
		std::wstring update_url_;
		bool contributors_loaded_ = false;
		bool contributors_loading_ = false;
	};
}

namespace winrt::LGTVCompanionUI::factory_implementation
{
	struct AboutPage : AboutPageT<AboutPage, implementation::AboutPage>
	{
	};
}
