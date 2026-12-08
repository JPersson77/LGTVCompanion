#pragma once
#include "ScriptingPage.g.h"

namespace winrt::LGTVCompanionUI::implementation
{
	struct ScriptingPage : ScriptingPageT<ScriptingPage>
	{
		ScriptingPage();

		void OnToggled(Windows::Foundation::IInspectable const&, Microsoft::UI::Xaml::RoutedEventArgs const&);
		fire_and_forget OnHelpClick(Windows::Foundation::IInspectable const&, Microsoft::UI::Xaml::RoutedEventArgs const&);
		void OnDiscordClick(Windows::Foundation::IInspectable const&, Microsoft::UI::Xaml::RoutedEventArgs const&);

	private:
		void Load();
		void Commit();
		bool loading_ = true;
	};
}

namespace winrt::LGTVCompanionUI::factory_implementation
{
	struct ScriptingPage : ScriptingPageT<ScriptingPage, implementation::ScriptingPage>
	{
	};
}
