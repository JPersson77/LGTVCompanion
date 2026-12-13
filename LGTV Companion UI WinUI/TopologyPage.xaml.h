#pragma once
#include "TopologyPage.g.h"
#include "Displays.h"

namespace winrt::LGTVCompanionUI::implementation
{
	struct TopologyPage : TopologyPageT<TopologyPage>
	{
		TopologyPage();

		fire_and_forget OnTopologyToggled(Windows::Foundation::IInspectable const&, Microsoft::UI::Xaml::RoutedEventArgs const&);
		void OnToggled(Windows::Foundation::IInspectable const&, Microsoft::UI::Xaml::RoutedEventArgs const&);
		fire_and_forget OnGuideStartClick(Windows::Foundation::IInspectable const&, Microsoft::UI::Xaml::RoutedEventArgs const&);
		fire_and_forget OnGuideNextClick(Windows::Foundation::IInspectable const&, Microsoft::UI::Xaml::RoutedEventArgs const&);
		void OnGuideCancelClick(Windows::Foundation::IInspectable const&, Microsoft::UI::Xaml::RoutedEventArgs const&);
		void OnHelpClick(Windows::Foundation::IInspectable const&, Microsoft::UI::Xaml::RoutedEventArgs const&);
		void OnGuideCrumbClicked(Microsoft::UI::Xaml::Controls::BreadcrumbBar const&, Microsoft::UI::Xaml::Controls::BreadcrumbBarItemClickedEventArgs const&);

	private:
		// The guide: introduction, then one step per display, then confirmation
		enum class Phase { Closed, Introduction, Matching, Finish };

		void Load();
		void Commit();
		void UpdateStatus();
		void SetPhase(Phase phase);
		void MoveWindowToDisplay(size_t index);
		bool StartGuide();
		void UpdateGuideCrumbs();

		bool loading_ = true;
		Phase phase_ = Phase::Closed;
		std::vector<displays::LgDisplay> displays_;
		size_t display_index_ = 0;
	};
}

namespace winrt::LGTVCompanionUI::factory_implementation
{
	struct TopologyPage : TopologyPageT<TopologyPage, implementation::TopologyPage>
	{
	};
}
