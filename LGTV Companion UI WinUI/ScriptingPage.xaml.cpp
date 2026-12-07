#include "pch.h"
#include "ScriptingPage.xaml.h"
#if __has_include("ScriptingPage.g.cpp")
#include "ScriptingPage.g.cpp"
#endif

using namespace winrt;
using namespace winrt::Microsoft::UI::Xaml;

namespace winrt::LGTVCompanionUI::implementation
{
	ScriptingPage::ScriptingPage()
	{
		InitializeComponent();
	}
}
