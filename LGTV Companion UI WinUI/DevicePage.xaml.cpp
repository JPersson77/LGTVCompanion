#include "pch.h"
#include "DevicePage.xaml.h"
#if __has_include("DevicePage.g.cpp")
#include "DevicePage.g.cpp"
#endif

using namespace winrt;
using namespace winrt::Microsoft::UI::Xaml;

namespace winrt::LGTVCompanionUI::implementation
{
	DevicePage::DevicePage()
	{
		InitializeComponent();
	}
}
