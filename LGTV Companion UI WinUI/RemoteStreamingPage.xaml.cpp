#include "pch.h"
#include "RemoteStreamingPage.xaml.h"
#if __has_include("RemoteStreamingPage.g.cpp")
#include "RemoteStreamingPage.g.cpp"
#endif

using namespace winrt;
using namespace winrt::Microsoft::UI::Xaml;

namespace winrt::LGTVCompanionUI::implementation
{
	RemoteStreamingPage::RemoteStreamingPage()
	{
		InitializeComponent();
	}
}
