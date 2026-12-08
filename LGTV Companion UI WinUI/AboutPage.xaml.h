#pragma once
#include "AboutPage.g.h"

namespace winrt::LGTVCompanionUI::implementation
{
	// Placeholder: the content of this page is added in a later change
	struct AboutPage : AboutPageT<AboutPage>
	{
		AboutPage();
	};
}

namespace winrt::LGTVCompanionUI::factory_implementation
{
	struct AboutPage : AboutPageT<AboutPage, implementation::AboutPage>
	{
	};
}
