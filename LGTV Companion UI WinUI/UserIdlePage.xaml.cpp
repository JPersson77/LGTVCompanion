#include "pch.h"
#include "UserIdlePage.xaml.h"
#if __has_include("UserIdlePage.g.cpp")
#include "UserIdlePage.g.cpp"
#endif

using namespace winrt;
using namespace winrt::Microsoft::UI::Xaml;

namespace winrt::LGTVCompanionUI::implementation
{
	UserIdlePage::UserIdlePage()
	{
		InitializeComponent();
	}
}
