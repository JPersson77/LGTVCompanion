#pragma once
#include "RemoteStreamingPage.g.h"

namespace winrt::LGTVCompanionUI::implementation
{
	// Placeholder: the content of this page is added in a later change
	struct RemoteStreamingPage : RemoteStreamingPageT<RemoteStreamingPage>
	{
		RemoteStreamingPage();
	};
}

namespace winrt::LGTVCompanionUI::factory_implementation
{
	struct RemoteStreamingPage : RemoteStreamingPageT<RemoteStreamingPage, implementation::RemoteStreamingPage>
	{
	};
}
