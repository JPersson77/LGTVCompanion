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
	repairPromptAccepted = false;
	ClearDirty();
}
