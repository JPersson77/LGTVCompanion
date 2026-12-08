#pragma once
#include "TopologyPage.g.h"

namespace winrt::LGTVCompanionUI::implementation
{
	// Placeholder: the content of this page is added in a later change
	struct TopologyPage : TopologyPageT<TopologyPage>
	{
		TopologyPage();
	};
}

namespace winrt::LGTVCompanionUI::factory_implementation
{
	struct TopologyPage : TopologyPageT<TopologyPage, implementation::TopologyPage>
	{
	};
}
