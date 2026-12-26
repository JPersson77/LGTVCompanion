#pragma once
#include <string>
#include <vector>
#include "../Common/device.h"

namespace helpers
{
	// co_await ResumeForeground(DispatcherQueue()) continues a coroutine on the UI thread
	inline auto ResumeForeground(winrt::Microsoft::UI::Dispatching::DispatcherQueue const& dispatcher)
	{
		struct awaitable
		{
			winrt::Microsoft::UI::Dispatching::DispatcherQueue dispatcher;
			bool await_ready() const noexcept { return false; }
			void await_resume() const noexcept {}
			void await_suspend(std::coroutine_handle<> handle) const { dispatcher.TryEnqueue([handle]() { handle(); }); }
		};
		return awaitable{ dispatcher };
	}

	// Assigns value to field and sets changed when it was different
	template <typename T, typename V> void Set(T& field, V const& value, bool& changed)
	{
		if (!(field == value))
		{
			field = value;
			changed = true;
		}
	}

	// A style or brush of the application resources (App.xaml and the WinUI resources)
	inline winrt::Microsoft::UI::Xaml::Style ResourceStyle(wchar_t const* key)
	{
		return winrt::Microsoft::UI::Xaml::Application::Current().Resources().Lookup(winrt::box_value(key)).as<winrt::Microsoft::UI::Xaml::Style>();
	}
	inline winrt::Microsoft::UI::Xaml::Media::Brush ResourceBrush(wchar_t const* key)
	{
		return winrt::Microsoft::UI::Xaml::Application::Current().Resources().Lookup(winrt::box_value(key)).as<winrt::Microsoft::UI::Xaml::Media::Brush>();
	}

	// Shows a help text in a popup below the "Learn more" link that was clicked, with an optional link
	void ShowHelp(winrt::Windows::Foundation::IInspectable const& anchor, wchar_t const* title, wchar_t const* text,
		wchar_t const* link_text = nullptr, wchar_t const* link_url = nullptr);

	// Fades and slides an element in when it becomes visible, and fades it out when it is hidden
	void AnimateVisibility(winrt::Microsoft::UI::Xaml::UIElement const& element);

	void AddExpanderHover(winrt::Microsoft::UI::Xaml::FrameworkElement const& page);

	// Asks for a configuration file to save to (save) or to read from. Returns its path, or empty.
	std::wstring PickConfigurationFile(HWND owner, bool save);

	std::wstring WindowTitle();				// "LGTV Companion v5.7.0", other processes find the UI by it
	std::wstring ExeFolder();				// with trailing backslash
	// The folder of the daemon and the updater, with trailing backslash: the folder of this
	// executable, or the one above it when the UI is installed in its own subfolder
	std::wstring InstallFolder();
	void OpenLink(std::wstring const& url);

	bool IsValidIp(std::wstring const& ip);
	// Parses one MAC address per line. Returns false and sets error when a line is not a MAC address.
	bool ParseMacAddresses(std::wstring const& text, std::vector<std::string>& macs, std::wstring& error);
	std::wstring JoinMacAddresses(std::vector<std::string> const& macs);

	// True when the device IP is on the subnet of one of the PC's network interfaces (or none can be determined)
	bool IsOnLocalSubnet(Device const& device);

	struct NetworkAdapter { std::wstring name; uint64_t luid = 0; };
	std::vector<NetworkAdapter> ListNetworkAdapters();

	// Strings in the system event log (event 1074) that are not known restart or shutdown words
	std::vector<std::string> UnknownEventLogStrings(std::vector<std::string> const& known);

	// The latest published release. reachable is false when GitHub could not be read. Blocking.
	struct ReleaseInfo
	{
		bool reachable = false;
		bool newer = false;				// newer than this build
		std::wstring version;			// the release tag, e.g. "v5.7.1"
		std::wstring notes;
		std::wstring download_url;		// the installer for this architecture, empty when there is none
	};
	ReleaseInfo LatestRelease();
	// True when a newer release than this build is published. Blocking.
	bool IsNewVersionAvailable();
	// Downloads the installer to the temporary folder and starts it. Blocking.
	bool DownloadAndRunInstaller(std::wstring const& url);

	// The people who contributed to the project, most contributions first (bots left out).
	// Empty when GitHub cannot be reached. Blocking.
	constexpr wchar_t CONTRIBUTORS_API_LINK[] = L"https://api.github.com/repos/JPersson77/LGTVCompanion/contributors?per_page=100";
	constexpr wchar_t CONTRIBUTORS_LINK[] = L"https://github.com/JPersson77/LGTVCompanion/graphs/contributors";
	struct Contributor { std::wstring login; std::wstring avatar_url; };
	std::vector<Contributor> FetchContributors();
}
