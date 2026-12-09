#include "pch.h"
#include "GeneralPage.xaml.h"
#if __has_include("GeneralPage.g.cpp")
#include "GeneralPage.g.cpp"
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
	GeneralPage::GeneralPage()
	{
		InitializeComponent();
		Load();
	}

	void GeneralPage::Load()
	{
		Preferences& prefs = AppState::Get().prefs;
		loading_ = true;
		UpdateCombo().SelectedIndex(std::clamp(prefs.updater_mode_, 0, 2));
		TimeoutBox().Value(std::clamp(prefs.power_on_timeout_, 5, 100));
		TimingCombo().SelectedIndex(std::clamp(prefs.shutdown_timing_, 0, 2));
		BuildRestartStrings();
		loading_ = false;
	}

	// The words in the system event log that tell a restart from a shutdown. Only shown when Windows
	// uses words the app does not know; the user then ticks the ones that mean "restart".
	void GeneralPage::BuildRestartStrings()
	{
		Preferences& prefs = AppState::Get().prefs;
		std::vector<std::string> list = prefs.event_log_restart_strings_custom_;
		list.insert(list.end(), prefs.event_log_shutdown_strings_custom_.begin(), prefs.event_log_shutdown_strings_custom_.end());
		std::vector<std::string> known = list;
		known.insert(known.end(), prefs.event_log_restart_strings_.begin(), prefs.event_log_restart_strings_.end());
		known.insert(known.end(), prefs.event_log_shutdown_strings_.begin(), prefs.event_log_shutdown_strings_.end());
		for (auto const& found : helpers::UnknownEventLogStrings(known))
			list.push_back(found);

		restart_strings_.clear();
		RestartStringsList().Children().Clear();
		if (list.empty())
		{
			RestartStringsInfo().Text(L"Automatic. The app can tell a restart from a shutdown on this system.");
			return;
		}
		RestartStringsInfo().Text(L"Tick every word or phrase that refers to a restart, and leave the others unticked.");
		for (auto const& entry : list)
		{
			CheckBox box;
			box.Content(box_value(hstring(tools::widen(entry))));
			auto const& restart = prefs.event_log_restart_strings_custom_;
			box.IsChecked(std::find(restart.begin(), restart.end(), entry) != restart.end());
			box.Click([weak = get_weak()](IInspectable const&, RoutedEventArgs const&)
			{
				auto self = weak.get();
				if (!self)
					return;
				Preferences& prefs = AppState::Get().prefs;
				prefs.event_log_restart_strings_custom_.clear();
				prefs.event_log_shutdown_strings_custom_.clear();
				for (auto const& [text, check] : self->restart_strings_)
				{
					if (check.IsChecked() && check.IsChecked().Value())
						prefs.event_log_restart_strings_custom_.push_back(text);
					else
						prefs.event_log_shutdown_strings_custom_.push_back(text);
				}
				AppState::Get().MarkDirty();
			});
			RestartStringsList().Children().Append(box);
			restart_strings_.push_back({ entry, box });
		}
	}

	void GeneralPage::Commit()
	{
		if (loading_)
			return;
		AppState& state = AppState::Get();
		bool changed = false;
		int previous_updater = state.prefs.updater_mode_;
		if (UpdateCombo().SelectedIndex() >= 0)
			helpers::Set(state.prefs.updater_mode_, UpdateCombo().SelectedIndex(), changed);
		double timeout = TimeoutBox().Value();
		if (!std::isnan(timeout))
			helpers::Set(state.prefs.power_on_timeout_, std::clamp((int)timeout, 5, 100), changed);
		if (TimingCombo().SelectedIndex() >= 0)
			helpers::Set(state.prefs.shutdown_timing_, TimingCombo().SelectedIndex(), changed);
		if (changed)
			state.MarkDirty();
		if (previous_updater == PREFS_UPDATER_OFF && state.prefs.updater_mode_ != PREFS_UPDATER_OFF && state.checkVersion)
			state.checkVersion();
	}

	void GeneralPage::OnSelectionChanged(IInspectable const&, SelectionChangedEventArgs const&) { Commit(); }
	void GeneralPage::OnNumberChanged(NumberBox const&, NumberBoxValueChangedEventArgs const&) { Commit(); }
	fire_and_forget GeneralPage::OnHelpClick(IInspectable const& sender, RoutedEventArgs const&)
	{
		auto strong = get_strong();
		hstring topic = unbox_value_or<hstring>(sender.as<FrameworkElement>().Tag(), L"");
		if (topic == L"global")
			co_await dialogs::MessageAsync(XamlRoot(), L"Global options", strings::HelpGlobal);
		else if (topic == L"timing")
			co_await dialogs::MessageAsync(XamlRoot(), L"Shutdown options", strings::HelpShutdownTiming);
		else if (restart_strings_.empty())
			co_await dialogs::MessageAsync(XamlRoot(), L"Shutdown options", strings::HelpRestartStringsAutomatic);
		else if (co_await dialogs::ConfirmAsync(XamlRoot(), L"Shutdown options", strings::HelpRestartStringsManual))
			helpers::OpenLink(RESTARTWORDSLINK);
	}
}
