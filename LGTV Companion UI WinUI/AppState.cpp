#include "pch.h"
#include "AppState.h"

AppState& AppState::Get()
{
	static AppState state;
	return state;
}
void AppState::MarkDirty()
{
	if (dirty)
		return;
	dirty = true;
	if (onDirtyChanged)
		onDirtyChanged();
}
void AppState::ClearDirty()
{
	dirty = false;
	if (onDirtyChanged)
		onDirtyChanged();
}
void AppState::Discard()
{
	prefs = Preferences(CONFIG_FILE);
	EnforceTopologyRule();
	repairPromptAccepted = false;
	ClearDirty();
}
bool AppState::AnyDeviceMatched() const
{
	for (auto const& device : prefs.devices_)
		if (!device.uniqueDeviceKey.empty())
			return true;
	return false;
}
bool AppState::EnforceTopologyRule()
{
	if (!prefs.topology_support_ || AnyDeviceMatched())
		return false;
	prefs.topology_support_ = false;
	return true;
}
