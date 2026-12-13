#include "pch.h"
#include "TopologyPage.xaml.h"
#if __has_include("TopologyPage.g.cpp")
#include "TopologyPage.g.cpp"
#endif

#include "AppState.h"
#include "Dialogs.h"
#include "Helpers.h"
#include "Strings.h"
#include "../Common/tools.h"

using namespace winrt;
using namespace winrt::Windows::Foundation;
using namespace winrt::Microsoft::UI::Xaml;
using namespace winrt::Microsoft::UI::Xaml::Controls;

namespace winrt::LGTVCompanionUI::implementation
{
	TopologyPage::TopologyPage()
	{
		InitializeComponent();
		Load();
	}

	void TopologyPage::Load()
	{
		Preferences& prefs = AppState::Get().prefs;
		loading_ = true;
		TopologySwitch().IsOn(prefs.topology_support_);
		LogonSwitch().IsOn(prefs.topology_keep_on_boot_);
		UpdateStatus();
		loading_ = false;
	}

	void TopologyPage::UpdateStatus()
	{
		auto const& devices = AppState::Get().prefs.devices_;
		size_t matched = 0;
		for (auto const& device : devices)
			if (!device.uniqueDeviceKey.empty())
				matched++;
		if (devices.empty())
			StatusText().Text(L"There are no devices yet.");
		else if (matched == 0)
			StatusText().Text(L"Not configured. Run the configuration guide to turn on multi-monitor support.");
		else
			StatusText().Text(hstring(std::to_wstring(matched) + L" of " + std::to_wstring(devices.size()) + (devices.size() == 1 ? L" device is" : L" devices are") + L" matched to a display."));

		// Like the Win32 UI: the option can only be turned on once a device is matched to a display,
		// which the configuration guide does
		bool matched_any = matched > 0;
		TopologySwitch().IsEnabled(matched_any);
		TopologyHint().Visibility(matched_any ? Visibility::Collapsed : Visibility::Visible);
		LogonSwitch().IsEnabled(matched_any && TopologySwitch().IsOn());
	}

	void TopologyPage::Commit()
	{
		LogonSwitch().IsEnabled(TopologySwitch().IsEnabled() && TopologySwitch().IsOn());
		if (loading_)
			return;
		AppState& state = AppState::Get();
		bool changed = false;
		helpers::Set(state.prefs.topology_support_, TopologySwitch().IsOn(), changed);
		helpers::Set(state.prefs.topology_keep_on_boot_, LogonSwitch().IsOn(), changed);
		if (changed)
			state.MarkDirty();
	}

	fire_and_forget TopologyPage::OnTopologyToggled(IInspectable const&, RoutedEventArgs const&)
	{
		if (loading_)
			co_return;
		auto strong = get_strong();
		if (TopologySwitch().IsOn())
		{
			bool allowed = co_await dialogs::ConfirmRepairingAsync(XamlRoot());
			if (allowed && !AppState::Get().AnyDeviceMatched())
				allowed = false;	// the switch is disabled until then; this is only a safeguard
			if (!allowed)
			{
				loading_ = true;
				TopologySwitch().IsOn(false);
				loading_ = false;
				co_return;
			}
		}
		Commit();
	}
	void TopologyPage::OnToggled(IInspectable const&, RoutedEventArgs const&) { Commit(); }

	// ---- configuration guide

	void TopologyPage::SetPhase(Phase phase)
	{
		phase_ = phase;
		GuidePanel().Visibility(phase == Phase::Closed ? Visibility::Collapsed : Visibility::Visible);
		GuideStartButton().IsEnabled(phase == Phase::Closed);
		GuideCombo().Visibility(phase == Phase::Matching ? Visibility::Visible : Visibility::Collapsed);
		switch (phase)
		{
		case Phase::Introduction:
			GuideTitle().Text(L"Before you start");
			GuideText().Text(
				L"1.  Ensure that all your webOS devices (2022 or later models, C2, G2, Z2 etc. required) are powered on and enabled, i.e. showing an image from your PC. Additionally you must enable \"Always Ready\" for your device.\n\n"
				L"2.  In case of multiple webOS devices, ensure that Windows is set to output an extended desktop, i.e. not a cloned desktop. You should be able to see, and freely move your mouse pointer between, the desktops of each webOS device.\n\n"
				L"3.  Click Start to match your physical devices with the device configuration in the app. In case an automatic configuration cannot be determined you will be asked to manually configure each physical device.\n\n"
				L"4.  Please note that when manual configuration is required this window moves to each webOS device in turn.");
			GuideNextButton().Content(box_value(L"Start"));
			break;
		case Phase::Matching:
			GuideTitle().Text(hstring(L"Display " + std::to_wstring(display_index_ + 1) + L" of " + std::to_wstring(displays_.size())));
			GuideText().Text(L"Select the device that corresponds to the display this window is shown on. Then click Next to continue with the next display.");
			GuideNextButton().Content(box_value(L"Next"));
			break;
		case Phase::Finish:
			GuideTitle().Text(L"All OK!");
			GuideText().Text(L"Click Finish to use this configuration, or Cancel to abort.");
			GuideNextButton().Content(box_value(L"Finish"));
			break;
		default:
			break;
		}
		UpdateGuideCrumbs();
	}

	void TopologyPage::UpdateGuideCrumbs()
	{
		auto steps = single_threaded_vector<IInspectable>();
		steps.Append(box_value(L"Before you start"));
		if (phase_ == Phase::Matching || phase_ == Phase::Finish)
		{
			size_t shown = phase_ == Phase::Finish ? displays_.size() : display_index_ + 1;
			for (size_t i = 0; i < shown && i < displays_.size(); i++)
				steps.Append(box_value(hstring(L"Display " + std::to_wstring(i + 1))));
		}
		if (phase_ == Phase::Finish)
			steps.Append(box_value(L"Finish"));
		GuideCrumbs().ItemsSource(steps);
	}
	void TopologyPage::OnGuideCrumbClicked(BreadcrumbBar const&, BreadcrumbBarItemClickedEventArgs const& args)
	{
		if (args.Index() == 0 && phase_ != Phase::Introduction)
			SetPhase(Phase::Introduction);
	}

	bool TopologyPage::StartGuide()
	{
		if (AppState::Get().prefs.devices_.empty())
			return false;
		SetPhase(Phase::Introduction);
		return true;
	}

	void TopologyPage::MoveWindowToDisplay(size_t index)
	{
		HWND hwnd = AppState::Get().hwnd;
		if (!hwnd || index >= displays_.size())
			return;
		AppState& state = AppState::Get();
		if (!state.hasPlacementBeforeGuide)
		{
			state.placementBeforeGuide.length = sizeof(WINDOWPLACEMENT);
			state.hasPlacementBeforeGuide = GetWindowPlacement(hwnd, &state.placementBeforeGuide) != FALSE;
		}
		if (IsZoomed(hwnd))
			ShowWindow(hwnd, SW_RESTORE);
		RECT window{};
		GetWindowRect(hwnd, &window);
		RECT const& area = displays_[index].work_area;
		int x = area.left + ((area.right - area.left) - (window.right - window.left)) / 2;
		int y = area.top + ((area.bottom - area.top) - (window.bottom - window.top)) / 2;
		SetWindowPos(hwnd, NULL, std::max(x, (int)area.left), std::max(y, (int)area.top), 0, 0, SWP_NOSIZE | SWP_NOZORDER);
	}

	fire_and_forget TopologyPage::OnGuideStartClick(IInspectable const&, RoutedEventArgs const&)
	{
		auto strong = get_strong();
		if (!StartGuide())
			co_await dialogs::MessageAsync(XamlRoot(), L"Error", L"Please configure devices before enabling and configuring this option");
	}

	fire_and_forget TopologyPage::OnGuideNextClick(IInspectable const&, RoutedEventArgs const&)
	{
		auto strong = get_strong();
		AppState& state = AppState::Get();
		auto& devices = state.prefs.devices_;

		if (phase_ == Phase::Introduction)
		{
			for (auto& device : devices)
				device.uniqueDeviceKeyTemporary.clear();
			displays_ = displays::QueryLgDisplays();
			display_index_ = 0;
			if (displays_.empty())
			{
				co_await dialogs::MessageAsync(XamlRoot(), L"No WebOS devices detected",
					L"To configure your devices, ensure that all your WebOS-devices are powered ON, connected to to your PC and enabled (with an extended desktop in case of multiple displays).");
				co_return;
			}
			if (devices.size() == 1 && displays_.size() == 1
				&& co_await dialogs::ConfirmAsync(XamlRoot(), L"Automatic match", L"Your device can be automatically configured.\n\nDo you want to accept the automatic configuration?"))
			{
				if (devices.size() == 1)
					devices[0].uniqueDeviceKeyTemporary = displays_[0].device_path;
				SetPhase(Phase::Finish);
				co_return;
			}
			GuideCombo().Items().Clear();
			for (size_t i = 0; i < devices.size(); i++)
				GuideCombo().Items().Append(box_value(hstring(tools::widen(devices[i].name) + L" (" + tools::widen(devices[i].ip) + L")")));
			GuideCombo().SelectedIndex(0);
			SetPhase(Phase::Matching);
			MoveWindowToDisplay(0);
		}
		else if (phase_ == Phase::Matching)
		{
			int selected = GuideCombo().SelectedIndex();
			if (selected < 0 || selected >= (int)devices.size() || display_index_ >= displays_.size())
				co_return;
			devices[selected].uniqueDeviceKeyTemporary = displays_[display_index_].device_path;
			display_index_++;
			if (display_index_ >= displays_.size())
				SetPhase(Phase::Finish);
			else
			{
				SetPhase(Phase::Matching);
				MoveWindowToDisplay(display_index_);
			}
		}
		else if (phase_ == Phase::Finish)
		{
			// Like the Win32 UI, finishing the guide always counts as a change to apply,
			// also when the same displays were matched again
			for (auto& device : devices)
				device.uniqueDeviceKey = device.uniqueDeviceKeyTemporary;
			state.EnforceTopologyRule();
			state.MarkDirty();
			SetPhase(Phase::Closed);
			loading_ = true;
			TopologySwitch().IsOn(state.prefs.topology_support_);
			loading_ = false;
			UpdateStatus();
		}
	}

	void TopologyPage::OnGuideCancelClick(IInspectable const&, RoutedEventArgs const&)
	{
		SetPhase(Phase::Closed);
	}

	void TopologyPage::OnHelpClick(IInspectable const& sender, RoutedEventArgs const&)
	{
		helpers::ShowHelp(sender, L"Multi-monitor support", strings::HelpTopology);
	}
}
