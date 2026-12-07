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

	// The list is only requested from GitHub when the user opens it
	fire_and_forget AboutPage::OnContributorsExpanding(Expander const&, ExpanderExpandingEventArgs const&)
	{
		if (contributors_loaded_ || contributors_loading_)
			co_return;
		auto strong = get_strong();
		contributors_loading_ = true;
		ContributorsProgress().Visibility(Visibility::Visible);
		ContributorsProgress().IsActive(true);

		auto dispatcher = DispatcherQueue();
		co_await winrt::resume_background();
		std::vector<helpers::Contributor> contributors = helpers::FetchContributors();
		co_await helpers::ResumeForeground(dispatcher);

		ContributorsProgress().IsActive(false);
		ContributorsProgress().Visibility(Visibility::Collapsed);
		contributors_loading_ = false;
		contributors_loaded_ = !contributors.empty();	// when it failed only the link is left, and opening again retries

		for (auto const& contributor : contributors)
		{
			// a plain circle with the avatar: PersonPicture draws the initials behind a transparent avatar
			Shapes::Ellipse picture;
			picture.Width(28);
			picture.Height(28);
			if (!contributor.avatar_url.empty())
			{
				try
				{
					std::wstring url = contributor.avatar_url + (contributor.avatar_url.find(L'?') == std::wstring::npos ? L"?s=56" : L"&s=56");
					Media::Imaging::BitmapImage image;
					image.DecodePixelWidth(56);
					image.UriSource(Uri(hstring(url)));
					Media::ImageBrush brush;
					brush.ImageSource(image);
					brush.Stretch(Media::Stretch::UniformToFill);
					picture.Fill(brush);
				}
				catch (hresult_error const&) {}
			}
			TextBlock name;
			name.Text(hstring(contributor.login));
			name.VerticalAlignment(VerticalAlignment::Center);
			name.TextTrimming(TextTrimming::CharacterEllipsis);
			StackPanel content;
			content.Orientation(Orientation::Horizontal);
			content.Spacing(10);
			content.Children().Append(picture);
			content.Children().Append(name);

			HyperlinkButton button;
			button.Content(content);
			button.Padding({ 6, 4, 10, 4 });
			button.HorizontalAlignment(HorizontalAlignment::Left);
			button.VerticalAlignment(VerticalAlignment::Center);
			try { button.NavigateUri(Uri(hstring(L"https://github.com/" + contributor.login))); }
			catch (hresult_error const&) {}
			ContributorsGrid().Children().Append(button);
		}
	}
}
