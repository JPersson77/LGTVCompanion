#include "pch.h"
#include "ScriptingPage.xaml.h"
#if __has_include("ScriptingPage.g.cpp")
#include "ScriptingPage.g.cpp"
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
	ScriptingPage::ScriptingPage()
	{
		InitializeComponent();
		Load();
	}
	void ScriptingPage::Load()
	{
		loading_ = true;
		ApiSwitch().IsOn(AppState::Get().prefs.external_api_support_);
		loading_ = false;
	}
	void ScriptingPage::Commit()
	{
		if (loading_)
			return;
		AppState& state = AppState::Get();
		bool changed = false;
		helpers::Set(state.prefs.external_api_support_, ApiSwitch().IsOn(), changed);
		if (changed)
			state.MarkDirty();
	}
	void ScriptingPage::OnToggled(IInspectable const&, RoutedEventArgs const&) { Commit(); }
	void ScriptingPage::OnDiscordClick(IInspectable const&, RoutedEventArgs const&)
	{
		helpers::OpenLink(DISCORDLINK);
	}
	void ScriptingPage::OnHelpClick(IInspectable const& sender, RoutedEventArgs const&)
	{
		helpers::ShowHelp(sender, L"External API", strings::HelpExternalApi);
	}
}
