#pragma once
#include "DevicesPage.g.h"

namespace winrt::LGTVCompanionUI::implementation
{
	struct DevicesPage : DevicesPageT<DevicesPage>
	{
		DevicesPage();

		void OnSizeChanged(Windows::Foundation::IInspectable const&, Microsoft::UI::Xaml::SizeChangedEventArgs const&);
		fire_and_forget OnAddClick(Windows::Foundation::IInspectable const&, Microsoft::UI::Xaml::RoutedEventArgs const&);
		fire_and_forget OnScanClick(Windows::Foundation::IInspectable const&, Microsoft::UI::Xaml::RoutedEventArgs const&);
		fire_and_forget OnRemoveAllClick(Windows::Foundation::IInspectable const&, Microsoft::UI::Xaml::RoutedEventArgs const&);
		void OnGuideClick(Windows::Foundation::IInspectable const&, Microsoft::UI::Xaml::RoutedEventArgs const&);
		fire_and_forget OnDonateClick(Windows::Foundation::IInspectable const&, Microsoft::UI::Xaml::RoutedEventArgs const&);

	private:
		enum class Action { Test, TurnOn, TurnOff };

		void Rebuild();
		Microsoft::UI::Xaml::UIElement BuildCard(int index);
		void UpdateActionButtons();
		fire_and_forget RunAction(int index, Action action);

		bool wide_ = true;
		std::vector<Microsoft::UI::Xaml::Controls::Button> action_buttons_;
	};
}

namespace winrt::LGTVCompanionUI::factory_implementation
{
	struct DevicesPage : DevicesPageT<DevicesPage, implementation::DevicesPage>
	{
	};
}
