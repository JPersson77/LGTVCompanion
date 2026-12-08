#pragma once
#include "UserIdlePage.g.h"

namespace winrt::LGTVCompanionUI::implementation
{
	// Placeholder: the content of this page is added in a later change
	struct UserIdlePage : UserIdlePageT<UserIdlePage>
	{
		UserIdlePage();
	};
}

namespace winrt::LGTVCompanionUI::factory_implementation
{
	struct UserIdlePage : UserIdlePageT<UserIdlePage, implementation::UserIdlePage>
	{
	};
}
