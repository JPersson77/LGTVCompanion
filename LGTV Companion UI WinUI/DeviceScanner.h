#pragma once
#include "../Common/preferences.h"

namespace scanner
{
	struct Result { int added = 0; bool changed = false; };

	// Finds LG devices known to Windows (PnP-X) and adds them to the configuration.
	// With replace, the current devices are removed first, but only when a device is found.
	// A device that is already configured (same MAC address) only gets its IP address updated.
	Result Scan(Preferences& prefs, bool replace);
}
