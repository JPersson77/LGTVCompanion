#include "pch.h"
#include "TopologyPage.xaml.h"
#if __has_include("TopologyPage.g.cpp")
#include "TopologyPage.g.cpp"
#endif

using namespace winrt;
using namespace winrt::Microsoft::UI::Xaml;

namespace winrt::LGTVCompanionUI::implementation
{
	TopologyPage::TopologyPage()
	{
		InitializeComponent();
	}
}
