#pragma once
#include "../Common/common_app_define.h"
#include "../Common/preferences.h"

// The configuration being edited and whether it differs from what is on disk.
// All pages read and write the configuration through AppState::Get().prefs.
struct AppState
{
	static AppState& Get();

	Preferences prefs{ CONFIG_FILE };
	bool dirty = false;
	bool repairPromptAccepted = false;	// the re-pairing prompt was answered with Yes
	bool newVersionAvailable = false;
	bool pendingUpdateCheck = false;	// the About page looks for an update when it opens
	HWND hwnd = nullptr;
	// The window placement before the multi-monitor guide moved the window to the displays.
	// That one is saved on exit, not the place the guide left the window at.
	bool hasPlacementBeforeGuide = false;
	WINDOWPLACEMENT placementBeforeGuide{};

	// Set by the main window
	std::function<void()> onDirtyChanged;
	std::function<void(std::wstring const& page, int parameter)> navigate;

	void MarkDirty();
	void ClearDirty();
	void Discard();		// reload the configuration from disk

	// True when at least one device is matched to a display (multi-monitor configuration guide)
	bool AnyDeviceMatched() const;
	// The multi-monitor topology option needs a matched device. Turns the option off when there
	// is none; call it after the devices are removed or replaced. True when it changed the option.
	bool EnforceTopologyRule();
};
