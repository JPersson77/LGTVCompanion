#pragma once
#include "GeneralPage.g.h"

namespace winrt::LGTVCompanionUI::implementation
{
	struct GeneralPage : GeneralPageT<GeneralPage>
	{
		GeneralPage();

		void OnSelectionChanged(Windows::Foundation::IInspectable const&, Microsoft::UI::Xaml::Controls::SelectionChangedEventArgs const&);
		void OnNumberChanged(Microsoft::UI::Xaml::Controls::NumberBox const&, Microsoft::UI::Xaml::Controls::NumberBoxValueChangedEventArgs const&);
		void OnHelpClick(Windows::Foundation::IInspectable const&, Microsoft::UI::Xaml::RoutedEventArgs const&);
		fire_and_forget OnBackupClick(Windows::Foundation::IInspectable const&, Microsoft::UI::Xaml::RoutedEventArgs const&);
		fire_and_forget OnRestoreClick(Windows::Foundation::IInspectable const&, Microsoft::UI::Xaml::RoutedEventArgs const&);

	private:
		void Load();
		void Commit();
		bool loading_ = true;
		void BuildRestartStrings();
		std::vector<std::pair<std::string, Microsoft::UI::Xaml::Controls::CheckBox>> restart_strings_;
	};
}

namespace winrt::LGTVCompanionUI::factory_implementation
{
	struct GeneralPage : GeneralPageT<GeneralPage, implementation::GeneralPage>
	{
	};
}
