#include "pch.h"
#include "Dialogs.h"
#include "AppState.h"
#include "Strings.h"

using namespace winrt;
using namespace winrt::Windows::Foundation;
using namespace winrt::Microsoft::UI::Xaml;
using namespace winrt::Microsoft::UI::Xaml::Controls;

namespace
{
	bool dialog_open = false;

	IInspectable textContent(hstring const& text)
	{
		TextBlock block;
		block.Text(text);
		block.TextWrapping(TextWrapping::Wrap);
		block.IsTextSelectionEnabled(true);
		ScrollViewer scroller;
		scroller.Content(block);
		scroller.MaxWidth(520);
		return scroller;
	}
}

namespace dialogs
{
	bool IsOpen() { return dialog_open; }

	IAsyncOperation<ContentDialogResult> ShowAsync(XamlRoot root, hstring title, IInspectable content, hstring primary, hstring secondary, hstring close, ContentDialogButton default_button)
	{
		if (dialog_open || !root)
			co_return ContentDialogResult::None;
		ContentDialog dialog;
		dialog.XamlRoot(root);
		dialog.Title(box_value(title));
		dialog.Content(content);
		if (!primary.empty()) dialog.PrimaryButtonText(primary);
		if (!secondary.empty()) dialog.SecondaryButtonText(secondary);
		if (!close.empty()) dialog.CloseButtonText(close);
		dialog.DefaultButton(default_button);
		if (auto element = root.Content().try_as<FrameworkElement>())
			dialog.RequestedTheme(element.ActualTheme());
		dialog_open = true;
		ContentDialogResult result = ContentDialogResult::None;
		try
		{
			result = co_await dialog.ShowAsync();
		}
		catch (hresult_error const&) {}
		dialog_open = false;
		dialog.Content(nullptr);	// lets the caller show the same content again
		co_return result;
	}
	IAsyncAction MessageAsync(XamlRoot root, hstring title, hstring text)
	{
		co_await ShowAsync(root, title, textContent(text), L"", L"", L"OK", ContentDialogButton::Close);
	}
	IAsyncOperation<bool> ConfirmAsync(XamlRoot root, hstring title, hstring text, hstring yes, hstring no)
	{
		auto result = co_await ShowAsync(root, title, textContent(text), yes, L"", no, ContentDialogButton::Primary);
		co_return result == ContentDialogResult::Primary;
	}
	IAsyncOperation<int32_t> ChooseAsync(XamlRoot root, hstring title, hstring text, hstring first, hstring second, hstring cancel)
	{
		auto result = co_await ShowAsync(root, title, textContent(text), first, second, cancel, ContentDialogButton::Primary);
		co_return result == ContentDialogResult::Primary ? 0 : (result == ContentDialogResult::Secondary ? 1 : 2);
	}
	IAsyncOperation<bool> ConfirmRepairingAsync(XamlRoot root)
	{
		AppState& state = AppState::Get();
		if (state.prefs.version_loaded_ >= 2 || state.repairPromptAccepted)
			co_return true;
		if (!(co_await ConfirmAsync(root, L"Device pairing", strings::RepairPrompt)))
			co_return false;
		state.prefs.resetSessionKeys(true);
		state.repairPromptAccepted = true;
		co_return true;
	}
}
