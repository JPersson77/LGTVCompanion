#include "pch.h"
#include "RemoteStreamingPage.xaml.h"
#if __has_include("RemoteStreamingPage.g.cpp")
#include "RemoteStreamingPage.g.cpp"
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
	RemoteStreamingPage::RemoteStreamingPage()
	{
		InitializeComponent();
		Load();
	}
	void RemoteStreamingPage::Load()
	{
		Preferences& prefs = AppState::Get().prefs;
		loading_ = true;
		SupportSwitch().IsOn(prefs.remote_streaming_host_support_);
		ModeCombo().SelectedIndex(prefs.remote_streaming_host_prefer_power_off_ ? 0 : 1);
		EndCombo().SelectedIndex(std::clamp(prefs.remote_streaming_host_end_mode_, 0, 2));
		loading_ = false;
		Commit();
	}
	void RemoteStreamingPage::Commit()
	{
		// the end mode only applies when the display is powered off during the stream
		ModeCombo().IsEnabled(SupportSwitch().IsOn());
		EndCombo().IsEnabled(SupportSwitch().IsOn() && ModeCombo().SelectedIndex() == 0);
		if (loading_)
			return;
		AppState& state = AppState::Get();
		bool changed = false;
		helpers::Set(state.prefs.remote_streaming_host_support_, SupportSwitch().IsOn(), changed);
		if (ModeCombo().SelectedIndex() >= 0)
			helpers::Set(state.prefs.remote_streaming_host_prefer_power_off_, ModeCombo().SelectedIndex() == 0, changed);
		if (EndCombo().SelectedIndex() >= 0)
			helpers::Set(state.prefs.remote_streaming_host_end_mode_, EndCombo().SelectedIndex(), changed);
		if (changed)
			state.MarkDirty();
	}
	void RemoteStreamingPage::OnToggled(IInspectable const&, RoutedEventArgs const&) { Commit(); }
	void RemoteStreamingPage::OnSelectionChanged(IInspectable const&, SelectionChangedEventArgs const&) { Commit(); }
	fire_and_forget RemoteStreamingPage::OnHelpClick(IInspectable const&, RoutedEventArgs const&)
	{
		auto strong = get_strong();
		co_await dialogs::MessageAsync(XamlRoot(), L"Remote streaming", strings::HelpRemoteStreaming);
	}
}
