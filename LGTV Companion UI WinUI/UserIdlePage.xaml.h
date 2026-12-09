#pragma once
#include "UserIdlePage.g.h"

namespace winrt::LGTVCompanionUI::implementation
{
	struct UserIdlePage : UserIdlePageT<UserIdlePage>
	{
		UserIdlePage();

		fire_and_forget OnIdleToggled(Windows::Foundation::IInspectable const&, Microsoft::UI::Xaml::RoutedEventArgs const&);
		void OnToggled(Windows::Foundation::IInspectable const&, Microsoft::UI::Xaml::RoutedEventArgs const&);
		void OnNumberChanged(Microsoft::UI::Xaml::Controls::NumberBox const&, Microsoft::UI::Xaml::Controls::NumberBoxValueChangedEventArgs const&);
		void OnAddProgramClick(Windows::Foundation::IInspectable const&, Microsoft::UI::Xaml::RoutedEventArgs const&);
		void OnAddKeyClick(Windows::Foundation::IInspectable const&, Microsoft::UI::Xaml::RoutedEventArgs const&);
		void OnPageKeyDown(Windows::Foundation::IInspectable const&, Microsoft::UI::Xaml::Input::KeyRoutedEventArgs const&);
		fire_and_forget OnHelpClick(Windows::Foundation::IInspectable const&, Microsoft::UI::Xaml::RoutedEventArgs const&);

	private:
		void Load();
		void Commit();
		void UpdateEnabledControls();
		void BuildProcessList();
		void BuildKeyList();
		fire_and_forget EditProgram(int index);		// -1 adds a program
		fire_and_forget DeleteProgram(int index);
		void SetKeyCapture(bool pending);

		bool loading_ = true;
		bool key_capture_pending_ = false;
	};
}

namespace winrt::LGTVCompanionUI::factory_implementation
{
	struct UserIdlePage : UserIdlePageT<UserIdlePage, implementation::UserIdlePage>
	{
	};
}
