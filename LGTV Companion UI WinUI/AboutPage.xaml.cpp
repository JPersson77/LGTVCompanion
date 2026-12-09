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

		AppState& state = AppState::Get();
		if (state.pendingUpdateCheck || state.newVersionAvailable)
		{
			state.pendingUpdateCheck = false;
			CheckForUpdateAsync();
		}
	}
	void AboutPage::OnCheckUpdatesClick(IInspectable const&, RoutedEventArgs const&)
	{
		CheckForUpdateAsync();
	}
	void AboutPage::ShowUpdateStatus(hstring const& text, bool busy)
	{
		update_busy_ = busy;
		UpdatePanel().Visibility(Visibility::Visible);
		UpdateStatus().Text(text);
		UpdateProgress().IsActive(busy);
		UpdateProgress().Visibility(busy ? Visibility::Visible : Visibility::Collapsed);
		CheckUpdatesButton().IsEnabled(!busy);
		UpdateButton().IsEnabled(!busy);
	}
	// Looks for a newer release and shows it here, with its release notes
	fire_and_forget AboutPage::CheckForUpdateAsync()
	{
		if (update_busy_)
			co_return;
		auto strong = get_strong();
		UpdateButton().Visibility(Visibility::Collapsed);
		UpdateNotesScroller().Visibility(Visibility::Collapsed);
		ShowUpdateStatus(L"Looking for an updated version...", true);

		auto dispatcher = DispatcherQueue();
		co_await winrt::resume_background();
		helpers::ReleaseInfo release = helpers::LatestRelease();
		co_await helpers::ResumeForeground(dispatcher);

		if (!release.reachable)
		{
			ShowUpdateStatus(L"Could not check for updates. Please check the internet connection and try again.", false);
			co_return;
		}
		AppState::Get().newVersionAvailable = release.newer;
		if (!release.newer)
		{
			ShowUpdateStatus(L"There is currently no updated version available.", false);
			co_return;
		}
		update_url_ = release.download_url;
		UpdateNotes().Text(hstring(release.notes));
		UpdateNotesScroller().Visibility(release.notes.empty() ? Visibility::Collapsed : Visibility::Visible);
		UpdateButton().Visibility(update_url_.empty() ? Visibility::Collapsed : Visibility::Visible);
		ShowUpdateStatus(hstring(std::wstring(APPNAME) + L" " + release.version + L" is available for download."), false);
	}
	// Downloads the installer of the new version and starts it. The installer closes this window.
	fire_and_forget AboutPage::OnUpdateClick(IInspectable const&, RoutedEventArgs const&)
	{
		if (update_busy_ || update_url_.empty())
			co_return;
		auto strong = get_strong();
		ShowUpdateStatus(L"Downloading the installer - please wait...", true);

		std::wstring url = update_url_;
		auto dispatcher = DispatcherQueue();
		co_await winrt::resume_background();
		bool started = helpers::DownloadAndRunInstaller(url);
		co_await helpers::ResumeForeground(dispatcher);

		ShowUpdateStatus(started ? L"The installer has been started." : L"The installer could not be downloaded. Please try again, or download it from the releases page.", false);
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
