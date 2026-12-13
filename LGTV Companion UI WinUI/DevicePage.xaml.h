#pragma once
#include "DevicePage.g.h"
#include "Helpers.h"

namespace winrt::LGTVCompanionUI::implementation
{
	struct DevicePage : DevicePageT<DevicePage>
	{
		DevicePage();
		void OnNavigatedTo(Microsoft::UI::Xaml::Navigation::NavigationEventArgs const&);

		void OnCrumbClicked(Microsoft::UI::Xaml::Controls::BreadcrumbBar const&, Microsoft::UI::Xaml::Controls::BreadcrumbBarItemClickedEventArgs const&);
		void SetTitle(hstring const& name);
		void OnTextChanged(Windows::Foundation::IInspectable const&, Microsoft::UI::Xaml::Controls::TextChangedEventArgs const&);
		void OnSelectionChanged(Windows::Foundation::IInspectable const&, Microsoft::UI::Xaml::Controls::SelectionChangedEventArgs const&);
		void OnToggled(Windows::Foundation::IInspectable const&, Microsoft::UI::Xaml::RoutedEventArgs const&);
		void OnNumberChanged(Microsoft::UI::Xaml::Controls::NumberBox const&, Microsoft::UI::Xaml::Controls::NumberBoxValueChangedEventArgs const&);
		void OnHelpClick(Windows::Foundation::IInspectable const&, Microsoft::UI::Xaml::RoutedEventArgs const&);
		fire_and_forget OnRemoveClick(Windows::Foundation::IInspectable const&, Microsoft::UI::Xaml::RoutedEventArgs const&);

	private:
		void Load();
		void Commit();			// controls -> device
		void UpdateEnabledControls();

		int index_ = -1;
		bool loading_ = true;
		std::vector<helpers::NetworkAdapter> adapters_;
	};
}

namespace winrt::LGTVCompanionUI::factory_implementation
{
	struct DevicePage : DevicePageT<DevicePage, implementation::DevicePage>
	{
	};
}
