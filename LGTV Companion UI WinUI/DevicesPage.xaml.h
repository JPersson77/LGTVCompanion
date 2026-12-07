#pragma once
#include "DevicesPage.g.h"

namespace winrt::LGTVCompanionUI::implementation
{
	// Placeholder: the content of this page is added in a later change
	struct DevicesPage : DevicesPageT<DevicesPage>
	{
		DevicesPage();
	};
}

namespace winrt::LGTVCompanionUI::factory_implementation
{
	struct DevicesPage : DevicesPageT<DevicesPage, implementation::DevicesPage>
	{
	};
}
