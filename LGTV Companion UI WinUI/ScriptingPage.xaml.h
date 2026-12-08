#pragma once
#include "ScriptingPage.g.h"

namespace winrt::LGTVCompanionUI::implementation
{
	// Placeholder: the content of this page is added in a later change
	struct ScriptingPage : ScriptingPageT<ScriptingPage>
	{
		ScriptingPage();
	};
}

namespace winrt::LGTVCompanionUI::factory_implementation
{
	struct ScriptingPage : ScriptingPageT<ScriptingPage, implementation::ScriptingPage>
	{
	};
}
