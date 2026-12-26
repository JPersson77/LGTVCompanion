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

#include <random>
#include <winrt/Windows.UI.ViewManagement.h>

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
		int choice = co_await dialogs::ChooseAsync(XamlRoot(), L"Donate via PayPal or GitHub Sponsors?", strings::Donate, L"PayPal", L"GitHub Sponsors");
		if (choice == 0)
			helpers::OpenLink(DONATELINK);
		else if (choice == 1)
			helpers::OpenLink(DONATELINK2);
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

	void AboutPage::OnCardPressed(IInspectable const&, Input::PointerRoutedEventArgs const&)
	{
		if (crt_playing_)
			return;
		auto now = std::chrono::steady_clock::now();
		std::erase_if(icon_taps_, [now](auto const& tap) { return now - tap > std::chrono::seconds(3); });
		icon_taps_.push_back(now);
		if (icon_taps_.size() < 5)
			return;
		icon_taps_.clear();
		if (!Windows::UI::ViewManagement::UISettings().AnimationsEnabled())
			return;

		auto storyboard = Resources().Lookup(box_value(L"CrtOffStoryboard")).as<Media::Animation::Storyboard>();
		if (crt_completed_.value == 0)
			crt_completed_ = storyboard.Completed([weak = get_weak()](auto&&, auto&&) {
				if (auto self = weak.get())
				{
					self->crt_playing_ = false;
					self->crt_quip_timer_.Start();	// the quip stays 4 seconds after the icon is back
				}
				});
		crt_playing_ = true;
		ShowCrtQuip(true);
		storyboard.Begin();
	}
	void AboutPage::ShowCrtQuip(bool show)
	{
		if (!crt_quip_timer_)
		{
			crt_quip_timer_ = DispatcherQueue().CreateTimer();
			crt_quip_timer_.Interval(std::chrono::seconds(4));
			crt_quip_timer_.IsRepeating(false);
			crt_quip_timer_.Tick([weak = get_weak()](auto&&, auto&&) {
				if (auto self = weak.get())
					self->ShowCrtQuip(false);
				});
		}
		crt_quip_timer_.Stop();	// a new effect within the 4 seconds starts the wait over, so it can't fire twice
		if (show)
		{
			constexpr int count = (int)std::size(strings::CrtQuips);
			static int last = -1;
			static std::mt19937 random{ std::random_device{}() };
			int pick = last < 0 ? std::uniform_int_distribution<int>(0, count - 1)(random)
				: (last + 1 + std::uniform_int_distribution<int>(0, count - 2)(random)) % count;
			last = pick;
			CrtQuipText().Text(strings::CrtQuips[pick]);
		}
		CrtQuipText().Visibility(show ? Visibility::Visible : Visibility::Collapsed);
		AppTextPanel().Opacity(show ? 0.0 : 1.0);
	}

	void AboutPage::OnPageLoaded(IInspectable const&, RoutedEventArgs const&)
	{
		ShowBirthday();
	}
	void AboutPage::ShowBirthday()
	{
		SYSTEMTIME now{};
		GetLocalTime(&now);
		int year = now.wYear, month = now.wMonth, day = now.wDay;
		if (month != 3 || day != 6 || year <= 2021)
			return;
		BirthdayText().Text(hstring(L"Hooray! LGTV Companion turns " + std::to_wstring(year - 2021) + L" today"));
		BirthdayText().Visibility(Visibility::Visible);

		static bool confetti_shown = false;
		Windows::UI::ViewManagement::UISettings ui_settings;
		if (confetti_shown || !ui_settings.AnimationsEnabled())
			return;
		confetti_shown = true;

		Canvas canvas = ConfettiCanvas();
		double width = canvas.ActualWidth() > 0 ? canvas.ActualWidth() : 800;
		double height = canvas.ActualHeight() > 0 ? canvas.ActualHeight() : 600;
		Media::RectangleGeometry clip;
		clip.Rect({ 0, 0, (float)width, (float)height });
		canvas.Clip(clip);

		std::vector<Windows::UI::Color> colors = {
			ui_settings.GetColorValue(Windows::UI::ViewManagement::UIColorType::Accent),
			{ 255, 255, 196, 0 }, { 255, 255, 64, 129 }, { 255, 0, 200, 255 }, { 255, 76, 217, 100 } };
		std::mt19937 random{ std::random_device{}() };
		auto between = [&random](double low, double high) { return std::uniform_real_distribution<double>(low, high)(random); };

		Media::Animation::Storyboard storyboard;
		auto animate = [&storyboard](DependencyObject const& target, hstring const& property, double from, double to, double begin, double duration) {
			Media::Animation::DoubleAnimation animation;
			animation.From(from);
			animation.To(to);
			animation.BeginTime(TimeSpan(std::chrono::milliseconds((int)(begin * 1000))));
			animation.Duration(DurationHelper::FromTimeSpan(std::chrono::milliseconds((int)(duration * 1000))));
			Media::Animation::Storyboard::SetTarget(animation, target);
			Media::Animation::Storyboard::SetTargetProperty(animation, property);
			storyboard.Children().Append(animation);
		};
		for (int i = 0; i < 40; i++)
		{
			Shapes::Rectangle piece;
			piece.Width(between(5, 9));
			piece.Height(between(8, 14));
			piece.Fill(Media::SolidColorBrush(colors[i % colors.size()]));
			piece.RenderTransformOrigin({ 0.5f, 0.5f });
			Media::CompositeTransform transform;
			transform.TranslateY(-20);
			piece.RenderTransform(transform);
			Canvas::SetLeft(piece, between(0, width));
			canvas.Children().Append(piece);

			double begin = between(0, 0.6), duration = between(2.0, 2.4);	// all pieces are down after about 3 seconds
			animate(transform, L"TranslateY", -20, height + 20, begin, duration);
			animate(transform, L"TranslateX", 0, between(-80, 80), begin, duration);
			animate(transform, L"Rotation", between(0, 360), between(-540, 540), begin, duration);
		}
		storyboard.Completed([canvas](auto&&, auto&&) { canvas.Children().Clear(); });
		storyboard.Begin();
	}
}
