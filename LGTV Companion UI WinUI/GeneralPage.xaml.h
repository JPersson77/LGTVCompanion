#pragma once
#include "GeneralPage.g.h"

namespace winrt::LGTVCompanionUI::implementation
{
	// Placeholder: the content of this page is added in a later change
	struct GeneralPage : GeneralPageT<GeneralPage>
	{
		GeneralPage();
	};
}

namespace winrt::LGTVCompanionUI::factory_implementation
{
	struct GeneralPage : GeneralPageT<GeneralPage, implementation::GeneralPage>
	{
	};
}
