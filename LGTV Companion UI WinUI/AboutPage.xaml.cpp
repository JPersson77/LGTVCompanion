#include "pch.h"
#include "AboutPage.xaml.h"
#if __has_include("AboutPage.g.cpp")
#include "AboutPage.g.cpp"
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
	AboutPage::AboutPage()
	{
		InitializeComponent();
		VersionText().Text(hstring(std::wstring(L"Version ") + APP_VERSION));
	}
	void AboutPage::OnCheckUpdatesClick(IInspectable const&, RoutedEventArgs const&)
	{
		helpers::LaunchUpdater();
	}
	void AboutPage::OnDiscordClick(IInspectable const&, RoutedEventArgs const&)
	{
		helpers::OpenLink(DISCORDLINK);
	}
	fire_and_forget AboutPage::OnDonateClick(IInspectable const&, RoutedEventArgs const&)
	{
		auto strong = get_strong();
		if (co_await dialogs::ConfirmAsync(XamlRoot(), L"Donate via PayPal?", strings::Donate))
			helpers::OpenLink(DONATELINK);
	}
}
