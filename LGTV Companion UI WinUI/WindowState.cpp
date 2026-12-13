#include "pch.h"
#include "WindowState.h"

namespace
{
	constexpr wchar_t KEY[] = L"Software\\JPersson\\LGTVCompanion";
	constexpr wchar_t PLACEMENT_VALUE[] = L"WindowPlacement";
	constexpr wchar_t PANE_VALUE[] = L"NavigationPaneOpen";

	// True when the title bar of the rectangle is on a display, so that the window can be moved
	bool isReachable(RECT const& rect)
	{
		POINT title = { rect.left + (rect.right - rect.left) / 2, rect.top + 16 };
		HMONITOR monitor = MonitorFromPoint(title, MONITOR_DEFAULTTONULL);
		if (!monitor)
			return false;
		MONITORINFO info = { sizeof(info) };
		return GetMonitorInfo(monitor, &info) && PtInRect(&info.rcWork, title);
	}

	// A placement saved on another display layout (e.g. a laptop screen before it was docked) can be
	// larger than the display it opens on: shrink it to the work area of that display and move it
	// fully onto it. The rectangle is in workspace coordinates, which differ from screen coordinates
	// by the taskbar when it is at the top or left of the primary display.
	void fitIntoWorkArea(RECT& rect)
	{
		MONITORINFO primary = { sizeof(primary) };
		if (!GetMonitorInfo(MonitorFromPoint({ 0, 0 }, MONITOR_DEFAULTTOPRIMARY), &primary))
			return;
		const LONG dx = primary.rcWork.left - primary.rcMonitor.left;
		const LONG dy = primary.rcWork.top - primary.rcMonitor.top;
		RECT screen = rect;
		OffsetRect(&screen, dx, dy);
		MONITORINFO info = { sizeof(info) };
		if (!GetMonitorInfo(MonitorFromRect(&screen, MONITOR_DEFAULTTONEAREST), &info))
			return;
		RECT const& area = info.rcWork;
		const LONG width = std::min(screen.right - screen.left, area.right - area.left);
		const LONG height = std::min(screen.bottom - screen.top, area.bottom - area.top);
		const LONG left = std::clamp(screen.left, area.left, area.right - width);
		const LONG top = std::clamp(screen.top, area.top, area.bottom - height);
		rect = { left - dx, top - dy, left - dx + width, top - dy + height };
	}
}

namespace window_state
{
	State Load(int min_width, int min_height)
	{
		State state;
		WINDOWPLACEMENT placement{};
		DWORD size = sizeof(placement);
		if (RegGetValue(HKEY_CURRENT_USER, KEY, PLACEMENT_VALUE, RRF_RT_REG_BINARY, NULL, &placement, &size) == ERROR_SUCCESS
			&& size == sizeof(placement) && placement.length == sizeof(placement))
		{
			RECT const& rect = placement.rcNormalPosition;
			if (rect.right - rect.left >= min_width && rect.bottom - rect.top >= min_height && isReachable(rect))
			{
				// never open minimized
				placement.showCmd = placement.showCmd == SW_SHOWMAXIMIZED ? SW_SHOWMAXIMIZED : SW_SHOWNORMAL;
				placement.flags = 0;
				fitIntoWorkArea(placement.rcNormalPosition);
				state.placement = placement;
				state.has_placement = true;
			}
		}
		DWORD pane = 0;
		size = sizeof(pane);
		if (RegGetValue(HKEY_CURRENT_USER, KEY, PANE_VALUE, RRF_RT_REG_DWORD, NULL, &pane, &size) == ERROR_SUCCESS)
		{
			state.has_pane = true;
			state.pane_open = pane != 0;
		}
		return state;
	}

	void Save(HWND hwnd, bool pane_open, WINDOWPLACEMENT const* given)
	{
		WINDOWPLACEMENT placement = { sizeof(placement) };
		if (given)
			placement = *given;
		else if (!GetWindowPlacement(hwnd, &placement))
			return;
		HKEY key = NULL;
		if (RegCreateKeyEx(HKEY_CURRENT_USER, KEY, 0, NULL, 0, KEY_SET_VALUE, NULL, &key, NULL) != ERROR_SUCCESS)
			return;
		RegSetValueEx(key, PLACEMENT_VALUE, 0, REG_BINARY, (BYTE const*)&placement, sizeof(placement));
		DWORD pane = pane_open ? 1 : 0;
		RegSetValueEx(key, PANE_VALUE, 0, REG_DWORD, (BYTE const*)&pane, sizeof(pane));
		RegCloseKey(key);
	}
}
