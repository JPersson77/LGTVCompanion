#pragma once
#include <string>
#include <vector>

namespace displays
{
	struct LgDisplay
	{
		std::string device_path;	// DISPLAYCONFIG_TARGET_DEVICE_NAME.monitorDevicePath, stored as Device::uniqueDeviceKey
		RECT work_area{};
	};

	// The active displays that Windows identifies as an LG TV
	std::vector<LgDisplay> QueryLgDisplays();
}
