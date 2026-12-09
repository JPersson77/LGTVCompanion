#pragma once

// Message and confirmation dialogs. Only one ContentDialog can be open at a time,
// so every dialog of the app is shown through these functions.
namespace dialogs
{
	enum class Answer { Yes, No, Cancel };

	// Shows a dialog with custom content. Returns the button that was used.
	winrt::Windows::Foundation::IAsyncOperation<winrt::Microsoft::UI::Xaml::Controls::ContentDialogResult> ShowAsync(
		winrt::Microsoft::UI::Xaml::XamlRoot root,
		winrt::hstring title,
		winrt::Windows::Foundation::IInspectable content,
		winrt::hstring primary,
		winrt::hstring secondary,
		winrt::hstring close,
		winrt::Microsoft::UI::Xaml::Controls::ContentDialogButton default_button = winrt::Microsoft::UI::Xaml::Controls::ContentDialogButton::Primary);

	winrt::Windows::Foundation::IAsyncAction MessageAsync(winrt::Microsoft::UI::Xaml::XamlRoot root, winrt::hstring title, winrt::hstring text);
	winrt::Windows::Foundation::IAsyncOperation<bool> ConfirmAsync(winrt::Microsoft::UI::Xaml::XamlRoot root, winrt::hstring title, winrt::hstring text,
		winrt::hstring yes = L"Yes", winrt::hstring no = L"No");
	// Three choices; returns 0 = first, 1 = second, 2 = cancel
	winrt::Windows::Foundation::IAsyncOperation<int32_t> ChooseAsync(winrt::Microsoft::UI::Xaml::XamlRoot root, winrt::hstring title, winrt::hstring text,
		winrt::hstring first, winrt::hstring second, winrt::hstring cancel = L"Cancel");

	// Enabling some options needs every device to be paired again when the configuration comes from an old version.
	// Returns true when the option can be enabled.
	winrt::Windows::Foundation::IAsyncOperation<bool> ConfirmRepairingAsync(winrt::Microsoft::UI::Xaml::XamlRoot root);

	bool IsOpen();
}
