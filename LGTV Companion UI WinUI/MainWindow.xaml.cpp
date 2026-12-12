#include "pch.h"
#include "MainWindow.xaml.h"
#if __has_include("MainWindow.g.cpp")
#include "MainWindow.g.cpp"
#endif

#include "AppState.h"
#include "Dialogs.h"
#include "Helpers.h"
#include "ServiceClient.h"
#include "WindowState.h"
#include "../Common/tools.h"

using namespace winrt;
using namespace winrt::Windows::Foundation;
using namespace winrt::Microsoft::UI::Xaml;
using namespace winrt::Microsoft::UI::Xaml::Controls;
using namespace winrt::Microsoft::UI::Windowing;

namespace
{
	// Window size in device independent pixels
	constexpr int START_WIDTH = 1180, START_HEIGHT = 820;
	constexpr int MIN_WIDTH = 720, MIN_HEIGHT = 520;

	Windows::UI::Xaml::Interop::TypeName pageType(std::wstring const& page)
	{
		if (page == L"device") return xaml_typename<LGTVCompanionUI::DevicePage>();
		if (page == L"general") return xaml_typename<LGTVCompanionUI::GeneralPage>();
		if (page == L"idle") return xaml_typename<LGTVCompanionUI::UserIdlePage>();
		if (page == L"topology") return xaml_typename<LGTVCompanionUI::TopologyPage>();
		if (page == L"streaming") return xaml_typename<LGTVCompanionUI::RemoteStreamingPage>();
		if (page == L"scripting") return xaml_typename<LGTVCompanionUI::ScriptingPage>();
		if (page == L"logs") return xaml_typename<LGTVCompanionUI::LogsPage>();
		if (page == L"about") return xaml_typename<LGTVCompanionUI::AboutPage>();
		if (page == L"guide") return xaml_typename<LGTVCompanionUI::GuidePage>();
		return xaml_typename<LGTVCompanionUI::DevicesPage>();
	}

	// The position of a page in the navigation pane, to slide in from the side it is on
	int paneIndex(std::wstring const& page)
	{
		static const wchar_t* order[] = { L"devices", L"general", L"idle", L"topology", L"streaming", L"scripting", L"logs", L"about" };
		std::wstring tag = page == L"device" || page == L"guide" ? L"devices" : page;
		for (int i = 0; i < (int)std::size(order); i++)
			if (tag == order[i])
				return i;
		return 0;
	}
	bool belowDevices(std::wstring const& page)
	{
		return page == L"device" || page == L"guide";
	}

	// The default place: centered on the work area of the display the window opens on. The default
	// size can be larger than that (e.g. 1080p at 150%): then the window is shrunk to fit.
	void centerInWorkArea(AppWindow const& window)
	{
		auto area = DisplayArea::GetFromWindowId(window.Id(), DisplayAreaFallback::Nearest).WorkArea();
		auto size = window.Size();
		int width = std::min(size.Width, area.Width);
		int height = std::min(size.Height, area.Height);
		window.MoveAndResize({ area.X + (area.Width - width) / 2, area.Y + (area.Height - height) / 2, width, height });
	}

	// Minimize, maximize and close are drawn by Windows. Every one of their colors is set here, to
	// those of the TitleBar control's own buttons and title in the app's theme: a color left unset
	// is filled in from the user's settings (e.g. the accent color on title bars) and does not match
	// the theme. Windows ignores the alpha of the glyph colors, so they are the Fluent text colors
	// (TextFillColorPrimary/Secondary/Tertiary) blended over the window background. The hover and
	// pressed backgrounds (SubtleFillColorSecondary/Tertiary) may be transparent. Windows keeps its
	// own red for close on hover. In high contrast, Windows' own colors are used.
	void setCaptionButtonColors(AppWindowTitleBar const& bar, ElementTheme theme)
	{
		using winrt::Windows::UI::Color;
		const Color transparent{ 0x00, 0xFF, 0xFF, 0xFF };
		bar.ButtonBackgroundColor(transparent);
		bar.ButtonInactiveBackgroundColor(transparent);

		HIGHCONTRAST high_contrast{ sizeof(high_contrast) };
		if (SystemParametersInfo(SPI_GETHIGHCONTRAST, sizeof(high_contrast), &high_contrast, 0) && (high_contrast.dwFlags & HCF_HIGHCONTRASTON))
		{
			bar.ButtonForegroundColor(nullptr);
			bar.ButtonHoverForegroundColor(nullptr);
			bar.ButtonHoverBackgroundColor(nullptr);
			bar.ButtonPressedForegroundColor(nullptr);
			bar.ButtonPressedBackgroundColor(nullptr);
			bar.ButtonInactiveForegroundColor(nullptr);
			return;
		}
		if (theme == ElementTheme::Default)
			theme = Application::Current().RequestedTheme() == ApplicationTheme::Dark ? ElementTheme::Dark : ElementTheme::Light;
		const bool dark = theme == ElementTheme::Dark;
		const Color glyph = dark ? Color{ 0xFF, 0xFF, 0xFF, 0xFF } : Color{ 0xFF, 0x1A, 0x1A, 0x1A };
		const Color glyph_pressed = dark ? Color{ 0xFF, 0xCC, 0xCC, 0xCC } : Color{ 0xFF, 0x5C, 0x5C, 0x5C };
		const Color glyph_inactive = dark ? Color{ 0xFF, 0x96, 0x96, 0x96 } : Color{ 0xFF, 0x86, 0x86, 0x86 };
		bar.ButtonForegroundColor(glyph);
		bar.ButtonHoverForegroundColor(glyph);
		bar.ButtonHoverBackgroundColor(dark ? Color{ 0x0F, 0xFF, 0xFF, 0xFF } : Color{ 0x09, 0x00, 0x00, 0x00 });
		bar.ButtonPressedForegroundColor(glyph_pressed);
		bar.ButtonPressedBackgroundColor(dark ? Color{ 0x0A, 0xFF, 0xFF, 0xFF } : Color{ 0x06, 0x00, 0x00, 0x00 });
		bar.ButtonInactiveForegroundColor(glyph_inactive);
	}

	// Drill in to a device or the guide, slide back out to Devices, slide sideways between the
	// pages of the pane
	Media::Animation::NavigationTransitionInfo transitionBetween(std::wstring const& from, std::wstring const& to)
	{
		using namespace Media::Animation;
		if (from.empty())
			return EntranceNavigationTransitionInfo();
		if (belowDevices(to) && !belowDevices(from))
			return DrillInNavigationTransitionInfo();
		SlideNavigationTransitionInfo slide;
		bool back_to_devices = belowDevices(from) && to == L"devices";
		slide.Effect(back_to_devices || paneIndex(to) < paneIndex(from) ? SlideNavigationTransitionEffect::FromLeft : SlideNavigationTransitionEffect::FromRight);
		return slide;
	}
}

namespace winrt::LGTVCompanionUI::implementation
{
	MainWindow::MainWindow()
	{
		InitializeComponent();

		// Other processes (a second instance, the updater, the installer) find the UI by this title
		Title(helpers::WindowTitle());
		ExtendsContentIntoTitleBar(true);
		SetTitleBar(AppTitleBar());

		HWND hwnd = nullptr;
		try_as<IWindowNative>()->get_WindowHandle(&hwnd);
		AppState& state = AppState::Get();
		state.hwnd = hwnd;

		// the caption buttons in the colors of the app's light or dark theme, also when it changes
		setCaptionButtonColors(AppWindow().TitleBar(), RootGrid().ActualTheme());
		RootGrid().ActualThemeChanged([this](FrameworkElement const& sender, IInspectable const&)
		{
			setCaptionButtonColors(AppWindow().TitleBar(), sender.ActualTheme());
		});

		double scale = GetDpiForWindow(hwnd) / 96.0;
		AppWindow().Resize({ (int)(START_WIDTH * scale), (int)(START_HEIGHT * scale) });
		if (auto presenter = AppWindow().Presenter().try_as<OverlappedPresenter>())
		{
			presenter.PreferredMinimumWidth((int)(MIN_WIDTH * scale));
			presenter.PreferredMinimumHeight((int)(MIN_HEIGHT * scale));
		}
		// the size, place and pane state of the last session
		window_state::State saved = window_state::Load((int)(MIN_WIDTH * scale), (int)(MIN_HEIGHT * scale));
		if (saved.has_placement)
		{
			// a maximized window is shown maximized right away; a normal one waits for Activate()
			if (saved.placement.showCmd != SW_SHOWMAXIMIZED)
				saved.placement.showCmd = SW_HIDE;
			SetWindowPlacement(hwnd, &saved.placement);
		}
		else
			centerInWorkArea(AppWindow());
		if (saved.has_pane)
			Nav().IsPaneOpen(saved.pane_open);
		if (HICON icon = LoadIcon(GetModuleHandle(NULL), L"IDI_APPICON"))
			AppWindow().SetIcon(Microsoft::UI::GetIconIdFromIcon(icon));

		close_message_ = RegisterWindowMessage(CUSTOM_MESSAGE_LGTVC_CLOSE);
		SetWindowSubclass(hwnd, SubclassProc, 1, (DWORD_PTR)this);
		AppWindow().Closing({ this, &MainWindow::OnClosing });

		helpers::AnimateVisibility(ChangesBar());
		helpers::AnimateVisibility(UpdateBar());
		state.onDirtyChanged = [this]() { UpdateChangesBar(); };
		state.navigate = [this](std::wstring const& page, int parameter) { Navigate(page, parameter); };

		Navigate(state.pendingUpdateCheck ? L"about" : L"devices", -1);
		if (state.prefs.updater_mode_ != PREFS_UPDATER_OFF)
			CheckVersionAsync();
	}

	LRESULT CALLBACK MainWindow::SubclassProc(HWND hwnd, UINT message, WPARAM wparam, LPARAM lparam, UINT_PTR, DWORD_PTR data)
	{
		auto self = (MainWindow*)data;
		if (message == self->close_message_ && message != 0)
		{
			// sent by the installer: close without asking
			self->close_confirmed_ = true;
			self->Close();
			return 0;
		}
		if (message == WM_COPYDATA)
		{
			auto cds = (PCOPYDATASTRUCT)lparam;
			if (cds && cds->dwData == NOTIFY_NEW_COMMANDLINE)
			{
				if (cds->cbData == 0)
					SetForegroundWindow(hwnd);
				else if (cds->lpData)
				{
					std::wstring command_line = (wchar_t*)cds->lpData;
					if (command_line == SHOW_UPDATES_COMMAND)
					{
						// from the "new version" notification: not inside the message from the other process
						self->DispatcherQueue().TryEnqueue([self, hwnd]()
							{
								AppState::Get().pendingUpdateCheck = true;
								self->Navigate(L"about", -1, true);
								SetForegroundWindow(hwnd);
							});
					}
					else if (!command_line.empty())
						ServiceClient::Get().SendCommandLine(command_line);
				}
			}
			return TRUE;
		}
		return DefSubclassProc(hwnd, message, wparam, lparam);
	}

	void MainWindow::OnPaneToggleRequested(TitleBar const&, IInspectable const&)
	{
		Nav().IsPaneOpen(!Nav().IsPaneOpen());
	}
	void MainWindow::OnBackRequested(TitleBar const&, IInspectable const&)
	{
		Navigate(L"devices", -1);
	}
	void MainWindow::OnSelectionChanged(NavigationView const&, NavigationViewSelectionChangedEventArgs const& args)
	{
		if (selecting_)
			return;
		if (auto item = args.SelectedItem().try_as<NavigationViewItem>())
			Navigate(std::wstring(unbox_value<hstring>(item.Tag())), -1);
	}

	void MainWindow::OnItemInvoked(NavigationView const&, NavigationViewItemInvokedEventArgs const& args)
	{
		// Devices is already selected on a device page and in the guide: clicking it goes back to the list
		auto item = args.InvokedItemContainer().try_as<NavigationViewItem>();
		if (item && unbox_value_or<hstring>(item.Tag(), L"") == L"devices" && belowDevices(current_page_))
			Navigate(L"devices", -1);
	}

	void MainWindow::Navigate(std::wstring const& page, int parameter, bool reload)
	{
		if (!reload && page == current_page_ && parameter == current_parameter_)
			return;
		std::wstring previous_page = current_page_;
		current_page_ = page;
		current_parameter_ = parameter;

		// a device page and the configuration guide belong to Devices in the navigation pane
		bool under_devices = page == L"device" || page == L"guide";
		std::wstring tag = under_devices ? L"devices" : page;
		selecting_ = true;
		auto select = [&](Windows::Foundation::Collections::IVector<IInspectable> const& items)
		{
			for (auto const& entry : items)
				if (auto item = entry.try_as<NavigationViewItem>())
					if (unbox_value<hstring>(item.Tag()) == tag)
						Nav().SelectedItem(item);
		};
		select(Nav().MenuItems());
		select(Nav().FooterMenuItems());
		selecting_ = false;

		AppTitleBar().IsBackButtonVisible(under_devices);
		if (reload)
			ContentFrame().Navigate(pageType(page), box_value(parameter), Media::Animation::SuppressNavigationTransitionInfo());
		else
			ContentFrame().Navigate(pageType(page), box_value(parameter), transitionBetween(previous_page, page));
		ContentFrame().BackStack().Clear();
	}
	void MainWindow::ReloadCurrentPage()
	{
		AppState& state = AppState::Get();
		if (current_page_ == L"device" && (current_parameter_ < 0 || current_parameter_ >= (int)state.prefs.devices_.size()))
			Navigate(L"devices", -1, true);
		else
			Navigate(current_page_, current_parameter_, true);
	}

	void MainWindow::UpdateChangesBar()
	{
		AppState& state = AppState::Get();
		ChangesBar().Visibility(state.dirty || applying_ ? Visibility::Visible : Visibility::Collapsed);
		ApplyProgress().IsActive(applying_);
		ApplyButton().IsEnabled(!applying_);
		DiscardButton().IsEnabled(!applying_);
		ChangesTitle().Text(applying_ ? L"Applying changes." : L"You have changes that aren't applied yet.");
		ChangesMessage().Text(applying_ ? L"Restarting the LGTV Companion service..." : L"Applying restarts the LGTV Companion service.");
	}

	fire_and_forget MainWindow::OnApplyClick(IInspectable const&, RoutedEventArgs const&)
	{
		auto strong = get_strong();
		co_await ApplyAsync();
	}
	fire_and_forget MainWindow::OnDiscardClick(IInspectable const&, RoutedEventArgs const&)
	{
		auto strong = get_strong();
		bool discard = co_await dialogs::ConfirmAsync(Content().XamlRoot(), L"Discard changes",
			L"All changes that are not applied yet will be lost.\n\nDo you want to discard the changes?", L"Discard", L"Cancel");
		if (!discard)
			co_return;
		AppState::Get().Discard();
		ReloadCurrentPage();
	}
	void MainWindow::OnUpdateClick(IInspectable const&, RoutedEventArgs const&)
	{
		AppState::Get().pendingUpdateCheck = true;
		Navigate(L"about", -1, true);
	}

	IAsyncOperation<bool> MainWindow::ApplyAsync()
	{
		auto strong = get_strong();
		AppState& state = AppState::Get();
		XamlRoot root = Content().XamlRoot();
		if (applying_)
			co_return false;

		for (size_t i = 0; i < state.prefs.devices_.size(); i++)
		{
			Device const& device = state.prefs.devices_[i];
			if (device.name.empty() || device.mac_addresses.empty() || !helpers::IsValidIp(tools::widen(device.ip)))
			{
				std::wstring name = device.name.empty() ? L"(no name)" : tools::widen(device.name);
				co_await dialogs::MessageAsync(root, L"Error",
					hstring(L"The configuration of the device \"" + name + L"\" is incorrect or missing information. A name, an IP address and at least one MAC address are needed.\n\nPlease correct before continuing."));
				co_return false;
			}
		}
		for (size_t i = 0; i < state.prefs.devices_.size(); i++)
		{
			if (helpers::IsOnLocalSubnet(state.prefs.devices_[i]))
				continue;
			std::wstring text = L"The device \"" + tools::widen(state.prefs.devices_[i].name) + L"\" with IP " + tools::widen(state.prefs.devices_[i].ip)
				+ L" is not on the same subnet as the PC. Please note that this might cause problems with waking up the TV. Please check the documentation and the configuration.\n\nDo you want to continue anyway?";
			bool proceed = co_await dialogs::ConfirmAsync(root, L"Warning", hstring(text), L"Continue", L"Cancel");
			if (!proceed)
				co_return false;
		}

		// the update check starts when updates are turned on, and only once the change is applied
		bool updates_turned_on = state.prefs.updater_mode_ != PREFS_UPDATER_OFF
			&& Preferences(CONFIG_FILE).updater_mode_ == PREFS_UPDATER_OFF;

		applying_ = true;
		UpdateChangesBar();
		if (!state.prefs.writeToDisk())
		{
			// nothing is restarted and the changes stay pending, so they can be applied again
			if (state.repairPromptAccepted)
				state.prefs.resetSessionKeys(true);	// writeToDisk() clears the request
			applying_ = false;
			UpdateChangesBar();
			co_await dialogs::MessageAsync(root, L"Error", L"The configuration could not be written. Nothing was changed; your changes are still pending.");
			co_return false;
		}

		auto dispatcher = DispatcherQueue();
		co_await winrt::resume_background();
		ServiceClient::RestartResult result = ServiceClient::Get().RestartService();
		co_await helpers::ResumeForeground(dispatcher);
		ServiceClient::Get().RestartDaemon();

		applying_ = false;
		state.repairPromptAccepted = false;
		state.ClearDirty();
		ReloadCurrentPage();	// device ids are assigned when the configuration is written
		if (updates_turned_on)
			CheckVersionAsync();

		if (result == ServiceClient::RestartResult::NotInstalled)
			co_await dialogs::MessageAsync(root, L"Error", L"The LGTV Companion service is not installed. Please reinstall the application");
		else if (result != ServiceClient::RestartResult::Ok)
			co_await dialogs::MessageAsync(root, L"Error", L"The configuration was saved, but the LGTV Companion service could not be restarted.");
		co_return true;
	}

	fire_and_forget MainWindow::CheckVersionAsync()
	{
		auto strong = get_strong();
		auto dispatcher = DispatcherQueue();
		co_await winrt::resume_background();
		bool available = helpers::IsNewVersionAvailable();
		co_await helpers::ResumeForeground(dispatcher);
		AppState::Get().newVersionAvailable = available;
		UpdateBar().Visibility(available ? Visibility::Visible : Visibility::Collapsed);
		UpdateBar().IsOpen(available);
	}

	void MainWindow::SaveWindowState()
	{
		AppState& state = AppState::Get();
		window_state::Save(state.hwnd, Nav().IsPaneOpen(), state.hasPlacementBeforeGuide ? &state.placementBeforeGuide : nullptr);
	}

	fire_and_forget MainWindow::OnClosing(Microsoft::UI::Windowing::AppWindow const&, Microsoft::UI::Windowing::AppWindowClosingEventArgs const& args)
	{
		if (close_confirmed_ || !AppState::Get().dirty)
		{
			SaveWindowState();
			co_return;
		}
		args.Cancel(true);
		if (applying_ || dialogs::IsOpen())
			co_return;
		auto strong = get_strong();
		int choice = co_await dialogs::ChooseAsync(Content().XamlRoot(), L"Unsaved configuration",
			L"You have made changes which are not yet applied.\n\nDo you want to apply the changes before exiting?", L"Apply", L"Don't apply", L"Cancel");
		if (choice == 2)
			co_return;
		if (choice == 0 && !(co_await ApplyAsync()))
			co_return;
		close_confirmed_ = true;
		Close();
	}
}
