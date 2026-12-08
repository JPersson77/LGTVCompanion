#include "pch.h"
#include "LogsPage.xaml.h"
#if __has_include("LogsPage.g.cpp")
#include "LogsPage.g.cpp"
#endif

using namespace winrt;
using namespace winrt::Microsoft::UI::Xaml;

namespace winrt::LGTVCompanionUI::implementation
{
	LogsPage::LogsPage()
	{
		InitializeComponent();
	}
}
