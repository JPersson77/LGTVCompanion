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
			StatusText().Text(L"No devices yet. Add them on the Devices page first.");
		else if (matched == 0)
			StatusText().Text(L"Not configured yet. Run the configuration guide to match your TVs to their displays.");
		else
			StatusText().Text(hstring(std::to_wstring(matched) + L" of " + std::to_wstring(devices.size()) + (devices.size() == 1 ? L" TV is" : L" TVs are") + L" matched to a display."));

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
				L"1.  Turn on all your LG TVs (2022 or later models, such as C2 or G2) and make sure each one shows a picture from this PC. \"Always Ready\" must be turned on in each TV's settings.\n\n"
				L"2.  With more than one TV, set Windows to extend the desktop, not duplicate it: you should be able to move the mouse pointer from one TV to the next.\n\n"
				L"3.  Click Start. If the TVs can't be matched automatically, you match each display yourself; this window then moves to each display in turn.");
			GuideNextButton().Content(box_value(L"Start"));
			break;
		case Phase::Matching:
			GuideTitle().Text(hstring(L"Display " + std::to_wstring(display_index_ + 1) + L" of " + std::to_wstring(displays_.size())));
			GuideText().Text(L"Choose the TV that shows this window, then click Next.");
			GuideNextButton().Content(box_value(L"Next"));
			break;
		case Phase::Finish:
			GuideTitle().Text(L"All displays matched");
			GuideText().Text(L"Click Finish to use these matches, or Cancel to keep the previous ones.");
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
			co_await dialogs::MessageAsync(XamlRoot(), L"No devices", L"Add your TVs on the Devices page before you run the configuration guide.");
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
				co_await dialogs::MessageAsync(XamlRoot(), L"No LG TVs found",
					L"Make sure all your LG TVs are turned on, connected to this PC and enabled in Windows. With more than one display, Windows must extend the desktop, not duplicate it.");
				co_return;
			}
			if (devices.size() == 1 && displays_.size() == 1
				&& co_await dialogs::ConfirmAsync(XamlRoot(), L"TV matched automatically", L"Your TV was matched to its display automatically.\n\nDo you want to use this match?"))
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
		helpers::ShowHelp(sender, L"Multi-monitor", strings::HelpTopology);
	}
}
