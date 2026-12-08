#pragma once
#include "DevicePage.g.h"

namespace winrt::LGTVCompanionUI::implementation
{
	// Placeholder: the content of this page is added in a later change
	struct DevicePage : DevicePageT<DevicePage>
	{
		DevicePage();
	};
}

namespace winrt::LGTVCompanionUI::factory_implementation
{
	struct DevicePage : DevicePageT<DevicePage, implementation::DevicePage>
	{
	};
}
