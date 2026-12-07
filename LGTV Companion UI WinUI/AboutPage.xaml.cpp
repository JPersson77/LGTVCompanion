#include "pch.h"
#include "AboutPage.xaml.h"
#if __has_include("AboutPage.g.cpp")
#include "AboutPage.g.cpp"
#endif

using namespace winrt;
using namespace winrt::Microsoft::UI::Xaml;

namespace winrt::LGTVCompanionUI::implementation
{
	AboutPage::AboutPage()
	{
		InitializeComponent();
	}
}
