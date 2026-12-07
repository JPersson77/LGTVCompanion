#include "pch.h"
#include "Displays.h"
#include "../Common/tools.h"

namespace
{
	BOOL CALLBACK monitorProc(HMONITOR monitor, HDC, LPRECT, LPARAM data)
	{
		auto targets = (std::vector<displays::LgDisplay>*)data;
		if (!targets)
			return FALSE;

		MONITORINFOEX info{};
		info.cbSize = sizeof(info);
		GetMonitorInfo(monitor, &info);

		UINT32 path_count = 0, mode_count = 0;
		if (GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &path_count, &mode_count))
		{
			targets->clear();
			return FALSE;
		}
		std::vector<DISPLAYCONFIG_PATH_INFO> paths(path_count);
		std::vector<DISPLAYCONFIG_MODE_INFO> modes(mode_count);
		if (QueryDisplayConfig(QDC_ONLY_ACTIVE_PATHS, &path_count, paths.data(), &mode_count, modes.data(), NULL))
		{
			targets->clear();
			return FALSE;
		}
		paths.resize(path_count);

		for (auto& path : paths)
		{
			DISPLAYCONFIG_SOURCE_DEVICE_NAME source{};
			source.header.type = DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME;
			source.header.size = sizeof(source);
			source.header.adapterId = path.sourceInfo.adapterId;
			source.header.id = path.sourceInfo.id;
			DisplayConfigGetDeviceInfo(&source.header);
			if (wcscmp(info.szDevice, source.viewGdiDeviceName) != 0)
				continue;

			DISPLAYCONFIG_TARGET_DEVICE_NAME target{};
			target.header.type = DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME;
			target.header.size = sizeof(target);
			target.header.adapterId = path.sourceInfo.adapterId;
			target.header.id = path.targetInfo.id;
			DisplayConfigGetDeviceInfo(&target.header);
			std::wstring friendly_name = tools::tolower(target.monitorFriendlyDeviceName);
			if (friendly_name.find(L"lg tv") != std::wstring::npos)
				targets->push_back({ tools::narrow(target.monitorDevicePath), info.rcWork });
		}
		return TRUE;
	}
}

namespace displays
{
	std::vector<LgDisplay> QueryLgDisplays()
	{
		std::vector<LgDisplay> targets;
		EnumDisplayMonitors(NULL, NULL, monitorProc, (LPARAM)&targets);
		return targets;
	}
}
