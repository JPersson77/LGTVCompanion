#include "pch.h"
#include "GuidePage.xaml.h"
#if __has_include("GuidePage.g.cpp")
#include "GuidePage.g.cpp"
#endif

#include "AppState.h"

using namespace winrt;
using namespace winrt::Windows::Foundation;
using namespace winrt::Microsoft::UI::Xaml;

namespace winrt::LGTVCompanionUI::implementation
{
	namespace
	{
		void open(wchar_t const* page)
		{
			AppState& state = AppState::Get();
			if (state.navigate)
				state.navigate(page, -1);
		}
	}

	GuidePage::GuidePage()
	{
		InitializeComponent();
		Crumbs().ItemsSource(single_threaded_vector<IInspectable>({ box_value(L"Devices"), box_value(L"Configuration guide") }));
	}
	void GuidePage::OnCrumbClicked(Controls::BreadcrumbBar const&, Controls::BreadcrumbBarItemClickedEventArgs const& args)
	{
		if (args.Index() == 0)
			open(L"devices");
	}
	void GuidePage::OnDevicesClick(IInspectable const&, RoutedEventArgs const&) { open(L"devices"); }
	void GuidePage::OnIdleClick(IInspectable const&, RoutedEventArgs const&) { open(L"idle"); }
	void GuidePage::OnGeneralClick(IInspectable const&, RoutedEventArgs const&) { open(L"general"); }
	void GuidePage::OnLogsClick(IInspectable const&, RoutedEventArgs const&) { open(L"logs"); }
}
