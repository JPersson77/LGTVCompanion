#pragma once
#include <windows.h>

// Remembers the size and position of the main window and whether the navigation pane is open,
// per user, in HKCU\Software\JPersson\LGTVCompanion. This is separate from config.json, which is
// shared by all users and the service.
namespace window_state
{
	struct State
	{
		bool has_placement = false;
		WINDOWPLACEMENT placement{};
		bool has_pane = false;
		bool pane_open = true;
	};

	// The saved state. A position that is no longer on any display (a monitor that was removed,
	// a changed layout) is left out, so the window opens at its default place. A size that is
	// larger than its display is shrunk and moved fully onto it.
	State Load(int min_width, int min_height);

	// Saves the placement of the window, or the given one, and the state of the pane
	void Save(HWND hwnd, bool pane_open, WINDOWPLACEMENT const* placement = nullptr);
}
