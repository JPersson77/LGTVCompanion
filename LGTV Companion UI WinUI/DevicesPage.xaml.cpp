#include "pch.h"
#include "DevicesPage.xaml.h"
#if __has_include("DevicesPage.g.cpp")
#include "DevicesPage.g.cpp"
#endif

#include "AppState.h"
#include "DeviceScanner.h"
#include "Dialogs.h"
#include "Helpers.h"
#include "ServiceClient.h"
#include "Strings.h"
#include "../Common/tools.h"

using namespace winrt;
using namespace winrt::Windows::Foundation;
using namespace winrt::Microsoft::UI::Xaml;
using namespace winrt::Microsoft::UI::Xaml::Controls;

namespace
{
	// Below this page width the actions of a device move to a second line
	constexpr double WIDE_LAYOUT_WIDTH = 900;

}

namespace winrt::LGTVCompanionUI::implementation
{
	DevicesPage::DevicesPage()
	{
		InitializeComponent();
		Rebuild();
	}

	void DevicesPage::OnSizeChanged(IInspectable const&, SizeChangedEventArgs const& args)
	{
		bool wide = args.NewSize().Width >= WIDE_LAYOUT_WIDTH;
		if (wide != wide_)
		{
			wide_ = wide;
			Rebuild();
		}
	}

	void DevicesPage::Rebuild()
	{
		AppState& state = AppState::Get();
		action_buttons_.clear();
		DeviceList().Children().Clear();
		for (int i = 0; i < (int)state.prefs.devices_.size(); i++)
			DeviceList().Children().Append(BuildCard(i));
		bool empty = state.prefs.devices_.empty();
		EmptyCard().Visibility(empty ? Visibility::Visible : Visibility::Collapsed);
		RemoveAllItem().IsEnabled(!empty);
		UpdateActionButtons();
	}

	UIElement DevicesPage::BuildCard(int index)
	{
		Device const& device = AppState::Get().prefs.devices_[index];
		weak_ref<DevicesPage> weak = get_weak();

		Border card;
		card.Style(helpers::ResourceStyle(L"CardStyle"));
		Grid grid;
		grid.Padding({ 16, 14, 8, 14 });
		grid.ColumnSpacing(16);
		grid.RowSpacing(wide_ ? 0 : 12);
		for (int i = 0; i < 5; i++)
		{
			ColumnDefinition column;
			column.Width(i == 1 ? GridLengthHelper::FromValueAndType(1, GridUnitType::Star) : GridLengthHelper::Auto());
			grid.ColumnDefinitions().Append(column);
		}
		for (int i = 0; i < 2; i++)
		{
			RowDefinition row;
			row.Height(GridLengthHelper::Auto());
			grid.RowDefinitions().Append(row);
		}

		// icon
		Border icon_box;
		icon_box.Width(48);
		icon_box.Height(48);
		icon_box.CornerRadius({ 8, 8, 8, 8 });
		icon_box.Background(helpers::ResourceBrush(L"ControlFillColorSecondaryBrush"));
		icon_box.VerticalAlignment(VerticalAlignment::Center);
		FontIcon icon;
		icon.Glyph(L"\xE7F4");
		icon_box.Child(icon);
		grid.Children().Append(icon_box);

		// name and details
		StackPanel text;
		text.VerticalAlignment(VerticalAlignment::Center);
		TextBlock name;
		name.Text(device.name.empty() ? hstring(L"(no name)") : hstring(tools::widen(device.name)));
		name.Style(helpers::ResourceStyle(L"BodyStrongTextBlockStyle"));
		name.FontSize(16);
		name.TextTrimming(TextTrimming::CharacterEllipsis);
		text.Children().Append(name);
		std::wstring details = tools::widen(device.ip);
		if (!device.mac_addresses.empty())
			details += L"  ·  " + tools::widen(device.mac_addresses[0]);
		if (device.mac_addresses.size() > 1)
			details += L" +" + std::to_wstring(device.mac_addresses.size() - 1);
		TextBlock info;
		info.Text(details);
		info.Style(helpers::ResourceStyle(L"RowDescriptionStyle"));
		text.Children().Append(info);
		Grid::SetColumn(text, 1);
		grid.Children().Append(text);

		// automatically manage
		StackPanel manage;
		manage.Orientation(Orientation::Horizontal);
		manage.Spacing(12);
		manage.VerticalAlignment(VerticalAlignment::Center);
		TextBlock manage_label;
		manage_label.Text(L"Automatically manage");
		manage_label.VerticalAlignment(VerticalAlignment::Center);
		manage_label.Foreground(helpers::ResourceBrush(L"TextFillColorSecondaryBrush"));
		manage.Children().Append(manage_label);
		ToggleSwitch enabled;
		enabled.Style(helpers::ResourceStyle(L"RowToggleStyle"));
		enabled.IsOn(device.enabled);
		Automation::AutomationProperties::SetName(enabled, L"Automatically manage this device");
		enabled.Toggled([weak, index](IInspectable const& sender, RoutedEventArgs const&)
		{
			auto self = weak.get();
			AppState& state = AppState::Get();
			if (!self || index >= (int)state.prefs.devices_.size())
				return;
			bool on = sender.as<ToggleSwitch>().IsOn();
			if (state.prefs.devices_[index].enabled == on)
				return;
			state.prefs.devices_[index].enabled = on;
			state.MarkDirty();
			self->UpdateActionButtons();
		});
		manage.Children().Append(enabled);
		Grid::SetColumn(manage, 2);
		grid.Children().Append(manage);

		// quick actions
		StackPanel actions;
		actions.Orientation(Orientation::Horizontal);
		actions.Spacing(8);
		actions.VerticalAlignment(VerticalAlignment::Center);
		auto addAction = [&](wchar_t const* label, Action action)
		{
			Button button;
			button.Content(box_value(label));
			button.Click([weak, index, action](IInspectable const&, RoutedEventArgs const&)
			{
				if (auto self = weak.get())
					self->RunAction(index, action);
			});
			actions.Children().Append(button);
			action_buttons_.push_back(button);
		};
		addAction(L"Test", Action::Test);
		addAction(L"Turn on", Action::TurnOn);
		addAction(L"Turn off", Action::TurnOff);
		if (wide_)
			Grid::SetColumn(actions, 3);
		else
		{
			Grid::SetRow(actions, 1);
			Grid::SetColumn(actions, 1);
			Grid::SetColumnSpan(actions, 4);
		}
		grid.Children().Append(actions);

		// open the device page
		Button open;
		open.Background(Media::SolidColorBrush(Microsoft::UI::Colors::Transparent()));
		open.BorderThickness({ 0, 0, 0, 0 });
		open.VerticalAlignment(VerticalAlignment::Center);
		open.Padding({ 10, 10, 10, 10 });
		FontIcon chevron;
		chevron.Glyph(L"\xE76C");
		chevron.FontSize(14);
		open.Content(chevron);
		ToolTipService::SetToolTip(open, box_value(L"Device settings"));
		Automation::AutomationProperties::SetName(open, L"Device settings");
		weak_ref<TextBlock> weak_name = make_weak(name);
		auto open_device = [index, weak_name]()
		{
			// the name of the device moves to the title of its page
			if (auto source = weak_name.get())
			{
				try { Media::Animation::ConnectedAnimationService::GetForCurrentView().PrepareToAnimate(L"DeviceName", source); }
				catch (hresult_error const&) {}
			}
			AppState::Get().navigate(L"device", index);
		};
		open.Click([open_device](IInspectable const&, RoutedEventArgs const&) { open_device(); });
		Grid::SetColumn(open, 4);
		grid.Children().Append(open);

		card.Child(grid);

		// the card reacts to the pointer like a button, and a click on its free space opens the device
		weak_ref<Border> weak_card = make_weak(card);
		auto paint = [weak_card](wchar_t const* brush)
		{
			if (auto target = weak_card.get())
				target.Background(helpers::ResourceBrush(brush));
		};
		card.PointerEntered([paint](IInspectable const&, Input::PointerRoutedEventArgs const&) { paint(L"CardBackgroundFillColorSecondaryBrush"); });
		card.PointerExited([paint](IInspectable const&, Input::PointerRoutedEventArgs const&) { paint(L"CardBackgroundFillColorDefaultBrush"); });
		card.PointerCanceled([paint](IInspectable const&, Input::PointerRoutedEventArgs const&) { paint(L"CardBackgroundFillColorDefaultBrush"); });
		card.ActualThemeChanged([paint](FrameworkElement const&, IInspectable const&) { paint(L"CardBackgroundFillColorDefaultBrush"); });
		card.PointerPressed([paint](IInspectable const&, Input::PointerRoutedEventArgs const&) { paint(L"ControlFillColorTertiaryBrush"); });
		card.PointerReleased([paint](IInspectable const&, Input::PointerRoutedEventArgs const&) { paint(L"CardBackgroundFillColorSecondaryBrush"); });
		card.Tapped([open_device, weak_card](IInspectable const&, Input::TappedRoutedEventArgs const& args)
		{
			// a click on a button or the switch of the card is theirs, not one that opens the device
			auto target = weak_card.get();
			for (auto element = args.OriginalSource().try_as<DependencyObject>(); element && target && element != target;
				element = Media::VisualTreeHelper::GetParent(element))
			{
				if (element.try_as<Primitives::ButtonBase>() || element.try_as<ToggleSwitch>())
					return;
			}
			open_device();
		});
		return card;
	}

	// Devices get their id when the configuration is applied, so they can only be controlled without pending changes
	void DevicesPage::UpdateActionButtons()
	{
		bool dirty = AppState::Get().dirty;
		for (auto const& button : action_buttons_)
		{
			button.IsEnabled(!dirty);
			ToolTipService::SetToolTip(button, dirty ? box_value(L"Apply the changes first") : nullptr);
		}
	}

	fire_and_forget DevicesPage::RunAction(int index, Action action)
	{
		auto strong = get_strong();
		AppState& state = AppState::Get();
		if (index >= (int)state.prefs.devices_.size())
			co_return;
		if (state.dirty)
		{
			co_await dialogs::MessageAsync(XamlRoot(), L"Information", L"Please apply unsaved changes before attempting to control the device");
			co_return;
		}
		std::string id = state.prefs.devices_[index].id;
		bool sent = true;
		if (action == Action::Test)
		{
			if (!(co_await dialogs::ConfirmAsync(XamlRoot(), L"Test device", strings::TestPrompt)))
				co_return;
			sent = ServiceClient::Get().PowerOff(id);
			if (sent)
			{
				co_await dialogs::MessageAsync(XamlRoot(), L"Test device", L"Click OK to power on the device again.");
				sent = ServiceClient::Get().PowerOn(id);
			}
		}
		else if (action == Action::TurnOn)
			sent = ServiceClient::Get().PowerOn(id);
		else
			sent = ServiceClient::Get().PowerOff(id);
		if (!sent)
			co_await dialogs::MessageAsync(XamlRoot(), L"Error", L"Failed to connect to named pipe. Service may be stopped.");
	}

	fire_and_forget DevicesPage::OnAddClick(IInspectable const&, RoutedEventArgs const&)
	{
		auto strong = get_strong();

		StackPanel panel;
		panel.Spacing(12);
		panel.Width(380);
		TextBox name;
		name.Header(box_value(L"Friendly name"));
		TextBox ip;
		ip.Header(box_value(L"IP address"));
		ip.PlaceholderText(L"192.168.1.50");
		TextBox macs;
		macs.Header(box_value(L"MAC addresses (one per line)"));
		macs.AcceptsReturn(true);
		macs.MinHeight(72);
		macs.PlaceholderText(L"AA:BB:CC:DD:EE:FF");
		TextBlock error;
		error.TextWrapping(TextWrapping::Wrap);
		error.Foreground(helpers::ResourceBrush(L"SystemFillColorCriticalBrush"));
		error.Visibility(Visibility::Collapsed);
		panel.Children().Append(name);
		panel.Children().Append(ip);
		panel.Children().Append(macs);
		panel.Children().Append(error);

		for (;;)
		{
			auto result = co_await dialogs::ShowAsync(XamlRoot(), L"Add device", panel, L"Add", L"", L"Cancel");
			if (result != ContentDialogResult::Primary)
				co_return;

			Device device;
			std::wstring problem;
			device.name = tools::narrow(std::wstring(name.Text()));
			device.ip = tools::narrow(std::wstring(ip.Text()));
			if (!helpers::ParseMacAddresses(std::wstring(macs.Text()), device.mac_addresses, problem))
				problem += L" Please correct before continuing.";
			else if (!helpers::IsValidIp(std::wstring(ip.Text())))
				problem = L"The IP address is invalid. Please correct before continuing.";
			else if (device.name.empty() || device.mac_addresses.empty())
				problem = L"A name, an IP address and at least one MAC address are needed.";
			if (!problem.empty())
			{
				error.Text(problem);
				error.Visibility(Visibility::Visible);
				continue;
			}
			device.subnet = tools::getSubnetMask(device.ip);
			AppState& state = AppState::Get();
			state.prefs.devices_.push_back(device);
			state.MarkDirty();
			state.navigate(L"device", (int)state.prefs.devices_.size() - 1);
			co_return;
		}
	}

	fire_and_forget DevicesPage::OnScanClick(IInspectable const&, RoutedEventArgs const&)
	{
		auto strong = get_strong();
		AppState& state = AppState::Get();
		bool replace = true;
		if (state.prefs.devices_.empty())
		{
			if (!(co_await dialogs::ConfirmAsync(XamlRoot(), L"Scanning", strings::ScanPrompt, L"Scan", L"Cancel")))
				co_return;
		}
		else
		{
			std::wstring text = strings::ScanPrompt;
			text += L"\n\nDo you want to replace the current devices with any discovered devices, or add them to the current list?";
			int choice = co_await dialogs::ChooseAsync(XamlRoot(), L"Scanning", hstring(text), L"Add", L"Replace", L"Cancel");
			if (choice == 2)
				co_return;
			replace = choice == 1;
		}
		scanner::Result result = scanner::Scan(state.prefs, replace);
		if (result.changed)
		{
			state.EnforceTopologyRule();	// replaced devices are no longer matched to displays
			state.MarkDirty();
			Rebuild();
		}
		std::wstring found = result.added == 1 ? L"1 new device found." : std::to_wstring(result.added) + L" new devices found.";
		co_await dialogs::MessageAsync(XamlRoot(), L"Scan results", hstring(found));
	}

	fire_and_forget DevicesPage::OnRemoveAllClick(IInspectable const&, RoutedEventArgs const&)
	{
		auto strong = get_strong();
		if (!(co_await dialogs::ConfirmAsync(XamlRoot(), L"Remove all devices", L"You are about to remove ALL devices.\n\nDo you want to continue?", L"Remove all", L"Cancel")))
			co_return;
		AppState& state = AppState::Get();
		state.prefs.devices_.clear();
		state.EnforceTopologyRule();
		state.MarkDirty();
		Rebuild();
	}

	void DevicesPage::OnGuideClick(IInspectable const&, RoutedEventArgs const&)
	{
		AppState& state = AppState::Get();
		if (state.navigate)
			state.navigate(L"guide", -1);
	}
	fire_and_forget DevicesPage::OnDonateClick(IInspectable const&, RoutedEventArgs const&)
	{
		auto strong = get_strong();
		int choice = co_await dialogs::ChooseAsync(XamlRoot(), L"Donate via PayPal or GitHub Sponsors?", strings::Donate, L"PayPal", L"GitHub Sponsors");
		if (choice == 0)
			helpers::OpenLink(DONATELINK);
		else if (choice == 1)
			helpers::OpenLink(DONATELINK2);
	}
}
