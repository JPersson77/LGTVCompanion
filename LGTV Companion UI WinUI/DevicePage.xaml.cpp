#include "pch.h"
#include "DevicePage.xaml.h"
#if __has_include("DevicePage.g.cpp")
#include "DevicePage.g.cpp"
#endif

#include "AppState.h"
#include "Dialogs.h"
#include "Strings.h"
#include "../Common/tools.h"

using namespace winrt;
using namespace winrt::Windows::Foundation;
using namespace winrt::Microsoft::UI::Xaml;
using namespace winrt::Microsoft::UI::Xaml::Controls;

namespace
{
	// order of the Wake-on-LAN radio buttons
	constexpr int WAKE_METHODS[] = { WOL_TYPE_AUTO, WOL_TYPE_NETWORKBROADCAST, WOL_TYPE_IP, WOL_TYPE_SUBNETBROADCAST };
	// the adapter list entry of a saved adapter that is not connected right now
	constexpr wchar_t ADAPTER_NOT_CONNECTED[] = L"(adapter not connected)";
}

namespace winrt::LGTVCompanionUI::implementation
{
	DevicePage::DevicePage()
	{
		InitializeComponent();
	}
	void DevicePage::OnNavigatedTo(Navigation::NavigationEventArgs const& args)
	{
		index_ = unbox_value_or<int>(args.Parameter(), -1);
		Load();
		// the name of the device comes from its card on the Devices page
		try
		{
			if (auto animation = Media::Animation::ConnectedAnimationService::GetForCurrentView().GetAnimation(L"DeviceName"))
				animation.TryStart(Crumbs());
		}
		catch (hresult_error const&) {}
	}

	void DevicePage::Load()
	{
		AppState& state = AppState::Get();
		if (index_ < 0 || index_ >= (int)state.prefs.devices_.size())
			return;
		Device const& device = state.prefs.devices_[index_];
		loading_ = true;

		SetTitle(device.name.empty() ? hstring(L"(no name)") : hstring(tools::widen(device.name)));
		NameBox().Text(tools::widen(device.name));
		IpBox().Text(tools::widen(device.ip));
		MacBox().Text(helpers::JoinMacAddresses(device.mac_addresses));

		int method = 0;
		for (int i = 0; i < 4; i++)
			if (WAKE_METHODS[i] == device.wake_method)
				method = i;
		WakeMethod().SelectedIndex(method);
		SubnetBox().Text(tools::widen(device.subnet));

		// a saved adapter that is not connected right now is still listed, so opening the page does not reset it
		adapters_ = helpers::ListNetworkAdapters();
		AdapterCombo().Items().Clear();
		AdapterCombo().Items().Append(box_value(L"Automatic"));
		int adapter = 0;
		for (size_t i = 0; i < adapters_.size(); i++)
		{
			AdapterCombo().Items().Append(box_value(hstring(adapters_[i].name)));
			if (adapters_[i].luid == device.network_interface_luid)
				adapter = (int)i + 1;
		}
		if (device.network_interface_luid != 0 && adapter == 0)
		{
			adapters_.push_back({ ADAPTER_NOT_CONNECTED, device.network_interface_luid });
			AdapterCombo().Items().Append(box_value(hstring(adapters_.back().name)));
			adapter = (int)adapters_.size();
		}
		AdapterCombo().SelectedIndex(adapter);

		PersistenceCombo().SelectedIndex(std::clamp(device.persistent_connection_level, 0, 2));
		FirmwareCombo().SelectedIndex(device.ssl ? 0 : 1);
		HdmiCombo().SelectedIndex(std::clamp(device.sourceHdmiInput, 1, 4) - 1);
		CheckInputSwitch().IsOn(device.check_hdmi_input_when_power_off);
		SetInputSwitch().IsOn(device.set_hdmi_input_on_power_on);
		DelayBox().Value(std::clamp(device.set_hdmi_input_on_power_on_delay, 0, 30));

		UpdateEnabledControls();
		loading_ = false;
	}

	void DevicePage::UpdateEnabledControls()
	{
		SubnetBox().IsEnabled(WakeMethod().SelectedIndex() == 3);
		DelayBox().IsEnabled(SetInputSwitch().IsOn());
		// the collapsed Wake-on-LAN card shows the chosen method and adapter
		int method = WakeMethod().SelectedIndex();
		auto items = WakeMethod().Items();
		if (method >= 0 && method < (int)items.Size())
		{
			std::wstring summary(unbox_value_or<hstring>(items.GetAt(method).as<RadioButton>().Content(), L""));
			int adapter = AdapterCombo().SelectedIndex();
			if (adapter > 0 && adapter <= (int)adapters_.size())
			{
				std::wstring const& name = adapters_[adapter - 1].name;
				summary += name == ADAPTER_NOT_CONNECTED ? L" method, sent from an adapter that is not connected" : L" method, sent from adapter " + name;
			}
			else
				summary += L" method, sent from any adapter";
			WakeSummary().Text(hstring(summary + L"."));
		}
	}

	void DevicePage::Commit()
	{
		AppState& state = AppState::Get();
		if (loading_ || index_ < 0 || index_ >= (int)state.prefs.devices_.size())
			return;
		Device& device = state.prefs.devices_[index_];
		bool changed = false;
		UpdateEnabledControls();

		helpers::Set(device.name, tools::narrow(std::wstring(NameBox().Text())), changed);
		SetTitle(device.name.empty() ? hstring(L"(no name)") : NameBox().Text());

		std::wstring ip = std::wstring(IpBox().Text());
		helpers::Set(device.ip, tools::narrow(ip), changed);
		IpError().Visibility(helpers::IsValidIp(ip) ? Visibility::Collapsed : Visibility::Visible);

		// MAC addresses are only taken over when every line is one
		std::vector<std::string> macs;
		std::wstring mac_error;
		if (helpers::ParseMacAddresses(std::wstring(MacBox().Text()), macs, mac_error))
		{
			helpers::Set(device.mac_addresses, macs, changed);
			if (macs.empty())
				mac_error = L"At least one MAC address is needed.";
		}
		MacError().Text(mac_error);
		MacError().Visibility(mac_error.empty() ? Visibility::Collapsed : Visibility::Visible);

		int method = WakeMethod().SelectedIndex();
		if (method >= 0 && method < 4)
			helpers::Set(device.wake_method, WAKE_METHODS[method], changed);
		if (device.wake_method == WOL_TYPE_SUBNETBROADCAST)
			helpers::Set(device.subnet, tools::narrow(std::wstring(SubnetBox().Text())), changed);
		else if (helpers::IsValidIp(ip))
			helpers::Set(device.subnet, tools::getSubnetMask(device.ip), changed);

		int adapter = AdapterCombo().SelectedIndex();
		if (adapter >= 0)
			helpers::Set(device.network_interface_luid, adapter == 0 ? 0ULL : adapters_[adapter - 1].luid, changed);

		if (PersistenceCombo().SelectedIndex() >= 0)
			helpers::Set(device.persistent_connection_level, PersistenceCombo().SelectedIndex(), changed);
		if (FirmwareCombo().SelectedIndex() >= 0)
			helpers::Set(device.ssl, FirmwareCombo().SelectedIndex() == 0, changed);
		if (HdmiCombo().SelectedIndex() >= 0)
			helpers::Set(device.sourceHdmiInput, HdmiCombo().SelectedIndex() + 1, changed);
		helpers::Set(device.check_hdmi_input_when_power_off, CheckInputSwitch().IsOn(), changed);
		helpers::Set(device.set_hdmi_input_on_power_on, SetInputSwitch().IsOn(), changed);
		double delay = DelayBox().Value();
		if (!std::isnan(delay))
			helpers::Set(device.set_hdmi_input_on_power_on_delay, std::clamp((int)delay, 0, 30), changed);

		if (changed)
			state.MarkDirty();
	}

	void DevicePage::SetTitle(hstring const& name)
	{
		Crumbs().ItemsSource(single_threaded_vector<IInspectable>({ box_value(L"Devices"), box_value(name) }));
	}
	void DevicePage::OnCrumbClicked(BreadcrumbBar const&, BreadcrumbBarItemClickedEventArgs const& args)
	{
		if (args.Index() == 0)
			AppState::Get().navigate(L"devices", -1);
	}
	void DevicePage::OnTextChanged(IInspectable const& sender, TextChangedEventArgs const&)
	{
		// Easter egg 
		if (sender == NameBox())
		{
			std::wstring name(NameBox().Text());
			size_t first = name.find_first_not_of(L" \t");
			name = first == std::wstring::npos ? L"" : name.substr(first, name.find_last_not_of(L" \t") - first + 1);
			NameHint().Text(tools::tolower(name) == L"wisely" ? L"A wise choice." : L"The name shown in the app, choose wisely.");
		}
		Commit();
	}
	void DevicePage::OnSelectionChanged(IInspectable const&, SelectionChangedEventArgs const&) { Commit(); }
	void DevicePage::OnToggled(IInspectable const&, RoutedEventArgs const&) { Commit(); }
	void DevicePage::OnNumberChanged(NumberBox const&, NumberBoxValueChangedEventArgs const&) { Commit(); }

	void DevicePage::OnHelpClick(IInspectable const& sender, RoutedEventArgs const&)
	{
		hstring topic = unbox_value_or<hstring>(sender.as<FrameworkElement>().Tag(), L"");
		if (topic == L"device")
			helpers::ShowHelp(sender, L"Device information", strings::HelpDevice);
		else if (topic == L"network")
			helpers::ShowHelp(sender, L"Wake-on-LAN", strings::HelpNetwork);
		else if (topic == L"connection")
			helpers::ShowHelp(sender, L"Connection", strings::HelpConnection);
		else
			helpers::ShowHelp(sender, L"Source input", strings::HelpSourceInput);
	}

	fire_and_forget DevicePage::OnRemoveClick(IInspectable const&, RoutedEventArgs const&)
	{
		auto strong = get_strong();
		if (!(co_await dialogs::ConfirmAsync(XamlRoot(), L"Remove device", L"You are about to remove this device.\n\nDo you want to continue?", L"Remove", L"Cancel")))
			co_return;
		AppState& state = AppState::Get();
		if (index_ >= 0 && index_ < (int)state.prefs.devices_.size())
		{
			loading_ = true;	// nothing more is written to the device
			state.prefs.devices_.erase(state.prefs.devices_.begin() + index_);
			state.EnforceTopologyRule();	// it may have been the only device matched to a display
			state.MarkDirty();
		}
		state.navigate(L"devices", -1);
	}
}
