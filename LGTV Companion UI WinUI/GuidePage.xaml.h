#pragma once
#include "GuidePage.g.h"

namespace winrt::LGTVCompanionUI::implementation
{
	// The configuration guide: the steps to set up a TV, illustrated with samples of the UI
	struct GuidePage : GuidePageT<GuidePage>
	{
		GuidePage();

		void OnDevicesClick(Windows::Foundation::IInspectable const&, Microsoft::UI::Xaml::RoutedEventArgs const&);
		void OnIdleClick(Windows::Foundation::IInspectable const&, Microsoft::UI::Xaml::RoutedEventArgs const&);
		void OnGeneralClick(Windows::Foundation::IInspectable const&, Microsoft::UI::Xaml::RoutedEventArgs const&);
		void OnLogsClick(Windows::Foundation::IInspectable const&, Microsoft::UI::Xaml::RoutedEventArgs const&);
		void OnCrumbClicked(Microsoft::UI::Xaml::Controls::BreadcrumbBar const&, Microsoft::UI::Xaml::Controls::BreadcrumbBarItemClickedEventArgs const&);
	};
}

namespace winrt::LGTVCompanionUI::factory_implementation
{
	struct GuidePage : GuidePageT<GuidePage, implementation::GuidePage>
	{
	};
}
