#pragma once
#include "LogsPage.g.h"

namespace winrt::LGTVCompanionUI::implementation
{
	// Placeholder: the content of this page is added in a later change
	struct LogsPage : LogsPageT<LogsPage>
	{
		LogsPage();
	};
}

namespace winrt::LGTVCompanionUI::factory_implementation
{
	struct LogsPage : LogsPageT<LogsPage, implementation::LogsPage>
	{
	};
}
