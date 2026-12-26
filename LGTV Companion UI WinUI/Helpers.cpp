#include "pch.h"
#include "Helpers.h"
#include "../Common/common_app_define.h"
#include "../Common/tools.h"
#include <iphlpapi.h>
#include <urlmon.h>
#include <winevt.h>
#include <nlohmann/json.hpp>
#include <shobjidl.h>

namespace helpers
{
	void ShowHelp(winrt::Windows::Foundation::IInspectable const& anchor, wchar_t const* title, wchar_t const* text,
		wchar_t const* link_text, wchar_t const* link_url)
	{
		using namespace winrt::Microsoft::UI::Xaml;
		using namespace winrt::Microsoft::UI::Xaml::Controls;
		auto element = anchor.try_as<FrameworkElement>();
		if (!element)
			return;
		StackPanel panel;
		panel.Spacing(8);
		panel.MaxWidth(420);
		TextBlock heading;
		heading.Text(title);
		heading.Style(ResourceStyle(L"BodyStrongTextBlockStyle"));
		panel.Children().Append(heading);
		TextBlock body;
		body.Text(text);
		body.TextWrapping(TextWrapping::Wrap);
		body.IsTextSelectionEnabled(true);
		ScrollViewer scroll;
		scroll.MaxHeight(360);
		scroll.Padding({ 0, 0, 12, 0 });
		scroll.Content(body);
		panel.Children().Append(scroll);
		if (link_text && link_url)
		{
			HyperlinkButton link;
			link.Content(winrt::box_value(winrt::hstring(link_text)));
			link.Padding({ 0, 0, 0, 0 });
			std::wstring url = link_url;
			link.Click([url](winrt::Windows::Foundation::IInspectable const&, RoutedEventArgs const&) { OpenLink(url); });
			panel.Children().Append(link);
		}
		Flyout flyout;
		flyout.Content(panel);
		flyout.Placement(Controls::Primitives::FlyoutPlacementMode::BottomEdgeAlignedLeft);
		flyout.ShowAt(element);
	}
	void AnimateVisibility(winrt::Microsoft::UI::Xaml::UIElement const& element)
	{
		using namespace winrt::Microsoft::UI::Composition;
		using winrt::Microsoft::UI::Xaml::Hosting::ElementCompositionPreview;
		using namespace std::chrono_literals;
		Compositor compositor = ElementCompositionPreview::GetElementVisual(element).Compositor();
		ElementCompositionPreview::SetIsTranslationEnabled(element, true);

		ScalarKeyFrameAnimation fade_in = compositor.CreateScalarKeyFrameAnimation();
		fade_in.Target(L"Opacity");
		fade_in.InsertKeyFrame(0.0f, 0.0f);
		fade_in.InsertKeyFrame(1.0f, 1.0f);
		fade_in.Duration(200ms);
		Vector3KeyFrameAnimation slide_in = compositor.CreateVector3KeyFrameAnimation();
		slide_in.Target(L"Translation");
		slide_in.InsertKeyFrame(0.0f, { 0.0f, -12.0f, 0.0f });
		slide_in.InsertKeyFrame(1.0f, { 0.0f, 0.0f, 0.0f });
		slide_in.Duration(250ms);
		CompositionAnimationGroup show = compositor.CreateAnimationGroup();
		show.Add(fade_in);
		show.Add(slide_in);
		ElementCompositionPreview::SetImplicitShowAnimation(element, show);

		ScalarKeyFrameAnimation fade_out = compositor.CreateScalarKeyFrameAnimation();
		fade_out.Target(L"Opacity");
		fade_out.InsertKeyFrame(1.0f, 0.0f);
		fade_out.Duration(150ms);
		ElementCompositionPreview::SetImplicitHideAnimation(element, fade_out);
	}
	namespace
	{
		// The header button of an Expander, the first ToggleButton named "ExpanderHeader" in its template
		winrt::Microsoft::UI::Xaml::Controls::Primitives::ToggleButton expanderHeader(winrt::Microsoft::UI::Xaml::DependencyObject const& root)
		{
			using namespace winrt::Microsoft::UI::Xaml;
			using namespace winrt::Microsoft::UI::Xaml::Controls;
			using winrt::Microsoft::UI::Xaml::Media::VisualTreeHelper;
			using winrt::Windows::Foundation::IInspectable;
			int count = VisualTreeHelper::GetChildrenCount(root);
			for (int i = 0; i < count; i++)
			{
				DependencyObject child = VisualTreeHelper::GetChild(root, i);
				if (auto button = child.try_as<Primitives::ToggleButton>(); button && button.Name() == L"ExpanderHeader")
					return button;
				if (auto found = expanderHeader(child))
					return found;
			}
			return nullptr;
		}
		void addHeaderHover(winrt::Microsoft::UI::Xaml::Controls::Primitives::ToggleButton const& header)
		{
			using namespace winrt::Microsoft::UI::Xaml;
			using namespace winrt::Microsoft::UI::Xaml::Controls;
			using winrt::Microsoft::UI::Xaml::Media::VisualTreeHelper;
			using winrt::Windows::Foundation::IInspectable;
			winrt::weak_ref<Primitives::ToggleButton> weak = winrt::make_weak(header);
			auto paint = [weak](wchar_t const* brush)
			{
				if (auto target = weak.get())
					target.Background(ResourceBrush(brush));
			};
			header.PointerEntered([paint](IInspectable const&, Input::PointerRoutedEventArgs const&) { paint(L"CardBackgroundFillColorSecondaryBrush"); });
			header.PointerExited([paint](IInspectable const&, Input::PointerRoutedEventArgs const&) { paint(L"ExpanderHeaderBackground"); });
			header.PointerCanceled([paint](IInspectable const&, Input::PointerRoutedEventArgs const&) { paint(L"ExpanderHeaderBackground"); });
			// a painted brush no longer follows the theme, so paint it again when the theme changes
			header.ActualThemeChanged([paint](FrameworkElement const&, IInspectable const&) { paint(L"ExpanderHeaderBackground"); });
			// the toggle button handles pressed and released itself, so listen to handled events too
			header.AddHandler(UIElement::PointerPressedEvent(), winrt::box_value(Input::PointerEventHandler(
				[paint](IInspectable const&, Input::PointerRoutedEventArgs const&) { paint(L"ControlFillColorTertiaryBrush"); })), true);
			header.AddHandler(UIElement::PointerReleasedEvent(), winrt::box_value(Input::PointerEventHandler(
				[paint](IInspectable const&, Input::PointerRoutedEventArgs const&) { paint(L"CardBackgroundFillColorSecondaryBrush"); })), true);
		}
		void addExpanderHovers(winrt::Microsoft::UI::Xaml::DependencyObject const& root)
		{
			using namespace winrt::Microsoft::UI::Xaml;
			using namespace winrt::Microsoft::UI::Xaml::Controls;
			using winrt::Microsoft::UI::Xaml::Media::VisualTreeHelper;
			using winrt::Windows::Foundation::IInspectable;
			int count = VisualTreeHelper::GetChildrenCount(root);
			for (int i = 0; i < count; i++)
			{
				DependencyObject child = VisualTreeHelper::GetChild(root, i);
				if (auto expander = child.try_as<Expander>())
				{
					expander.ApplyTemplate();	// in case it has not been laid out yet
					if (auto header = expanderHeader(expander))
						addHeaderHover(header);
				}
				addExpanderHovers(child);
			}
		}
	}
	// WinUI's Expander only highlights its chevron when the pointer is over the header. The header is a
	// ToggleButton whose Background the template never changes, so it can be painted from code.
	void AddExpanderHover(winrt::Microsoft::UI::Xaml::FrameworkElement const& page)
	{
		using namespace winrt::Microsoft::UI::Xaml;
		auto token = std::make_shared<winrt::event_token>();
		*token = page.Loaded([token](winrt::Windows::Foundation::IInspectable const& sender, RoutedEventArgs const&)
		{
			auto root = sender.as<FrameworkElement>();
			root.Loaded(*token);	// once per page
			addExpanderHovers(root);
		});
	}
	std::wstring PickConfigurationFile(HWND owner, bool save)
	{
		std::wstring result;
		winrt::com_ptr<IFileDialog> dialog;
		if (FAILED(CoCreateInstance(save ? CLSID_FileSaveDialog : CLSID_FileOpenDialog, nullptr, CLSCTX_INPROC_SERVER, IID_PPV_ARGS(dialog.put()))))
			return result;
		COMDLG_FILTERSPEC filters[] = { { L"LGTV Companion configuration", L"*.json" }, { L"All files", L"*.*" } };
		dialog->SetFileTypes(2, filters);
		dialog->SetDefaultExtension(L"json");
		DWORD options = 0;
		dialog->GetOptions(&options);
		dialog->SetOptions(options | FOS_FORCEFILESYSTEM | (save ? FOS_OVERWRITEPROMPT : FOS_FILEMUSTEXIST));
		if (save)
			dialog->SetFileName(L"LGTV Companion configuration.json");
		if (FAILED(dialog->Show(owner)))
			return result;
		winrt::com_ptr<IShellItem> item;
		PWSTR path = nullptr;
		if (SUCCEEDED(dialog->GetResult(item.put())) && SUCCEEDED(item->GetDisplayName(SIGDN_FILESYSPATH, &path)) && path)
		{
			result = path;
			CoTaskMemFree(path);
		}
		return result;
	}
	std::wstring WindowTitle()
	{
		std::wstring title = APPNAME; title += L" v"; title += APP_VERSION;
		return title;
	}
	std::wstring ExeFolder()
	{
		wchar_t buffer[MAX_PATH]{};
		GetModuleFileName(NULL, buffer, MAX_PATH);
		std::wstring path = buffer;
		return path.substr(0, path.find_last_of(L"\\/") + 1);
	}
	std::wstring InstallFolder()
	{
		std::wstring folder = ExeFolder();
		if (GetFileAttributes((folder + L"LGTVdaemon.exe").c_str()) != INVALID_FILE_ATTRIBUTES || folder.size() < 2)
			return folder;
		std::wstring parent = folder.substr(0, folder.find_last_of(L"\\/", folder.size() - 2) + 1);
		if (!parent.empty() && GetFileAttributes((parent + L"LGTVdaemon.exe").c_str()) != INVALID_FILE_ATTRIBUTES)
			return parent;
		return folder;
	}
	void OpenLink(std::wstring const& url)
	{
		ShellExecute(NULL, L"open", url.c_str(), NULL, NULL, SW_SHOW);
	}
	bool IsValidIp(std::wstring const& ip)
	{
		IN_ADDR address{};
		return InetPton(AF_INET, ip.c_str(), &address) == 1 && address.S_un.S_addr != 0;
	}
	bool ParseMacAddresses(std::wstring const& text, std::vector<std::string>& macs, std::wstring& error)
	{
		macs.clear();
		std::string line;
		auto flush = [&]() -> bool
		{
			if (line.empty())
				return true;
			if (line.size() != 12)
				return false;
			std::string mac;
			for (size_t i = 0; i < 12; i += 2)
			{
				if (i) mac += ':';
				mac += line.substr(i, 2);
			}
			macs.push_back(mac);
			line.clear();
			return true;
		};
		for (wchar_t wc : text)
		{
			wchar_t c = (wchar_t)towupper(wc);
			if (c == L'\r' || c == L'\n')
			{
				if (!flush())
				{
					error = L"One or several MAC addresses is incorrect.";
					return false;
				}
			}
			else if (c == L':' || c == L'-' || c == L' ' || c == L',' || c == L';' || c == L'.' || c == L'\t')
				continue;
			else if ((c >= L'0' && c <= L'9') || (c >= L'A' && c <= L'F'))
				line += (char)c;
			else
			{
				error = L"One or several MAC addresses contain illegal characters.";
				return false;
			}
		}
		if (!flush())
		{
			error = L"One or several MAC addresses is incorrect.";
			return false;
		}
		return true;
	}
	std::wstring JoinMacAddresses(std::vector<std::string> const& macs)
	{
		std::wstring text;
		for (auto const& mac : macs)
		{
			if (!text.empty())
				text += L"\r";
			text += tools::widen(mac);
		}
		return text;
	}
	bool IsOnLocalSubnet(Device const& device)
	{
		std::vector<std::string> local = tools::getLocalIP();	// "a.b.c.d/CIDR"
		if (local.empty())
			return true;
		for (auto const& entry : local)
		{
			std::vector<std::string> parts = tools::stringsplit(entry, "/");
			if (parts.size() < 2)
				continue;
			int cidr = atoi(parts[1].c_str());
			uint32_t mask = cidr <= 0 ? 0 : (cidr >= 32 ? 0xFFFFFFFF : ~((1u << (32 - cidr)) - 1));
			IN_ADDR address{};
			address.S_un.S_addr = htonl(mask);
			char dotted[INET_ADDRSTRLEN]{};
			inet_ntop(AF_INET, &address, dotted, sizeof(dotted));
			if (tools::isSameSubnet(device.ip.c_str(), parts[0].c_str(), dotted))
				return true;
		}
		return false;
	}
	std::vector<NetworkAdapter> ListNetworkAdapters()
	{
		std::vector<NetworkAdapter> adapters;
		ULONG size = 16 * 1024;
		std::vector<BYTE> buffer;
		ULONG result = ERROR_BUFFER_OVERFLOW;
		for (int attempt = 0; attempt < 3 && result == ERROR_BUFFER_OVERFLOW; attempt++)
		{
			buffer.resize(size);
			result = GetAdaptersAddresses(AF_UNSPEC, GAA_FLAG_INCLUDE_ALL_INTERFACES, NULL, (PIP_ADAPTER_ADDRESSES)buffer.data(), &size);
		}
		if (result != NO_ERROR)
			return adapters;
		for (auto adapter = (PIP_ADAPTER_ADDRESSES)buffer.data(); adapter; adapter = adapter->Next)
		{
			if (adapter->OperStatus != IfOperStatusUp)
				continue;
			if (adapter->IfType == IF_TYPE_SOFTWARE_LOOPBACK || adapter->IfType == IF_TYPE_TUNNEL || adapter->IfType == IF_TYPE_PPP || adapter->IfType == IF_TYPE_PROP_VIRTUAL)
				continue;
			bool has_ipv4 = false, is_loopback = false;
			for (auto unicast = adapter->FirstUnicastAddress; unicast; unicast = unicast->Next)
			{
				if (unicast->Address.lpSockaddr->sa_family != AF_INET)
					continue;
				has_ipv4 = true;
				auto ipv4 = (sockaddr_in*)unicast->Address.lpSockaddr;
				if (ipv4->sin_addr.S_un.S_addr == htonl(INADDR_LOOPBACK))
					is_loopback = true;
			}
			if (has_ipv4 && !is_loopback)
				adapters.push_back({ adapter->FriendlyName, adapter->Luid.Value });
		}
		return adapters;
	}
	std::vector<std::string> UnknownEventLogStrings(std::vector<std::string> const& known)
	{
		std::vector<std::string> found;
		EVT_HANDLE query = EvtQuery(NULL, L"System", L"Event/System[EventID=1074]", EvtQueryChannelPath | EvtQueryReverseDirection);
		if (!query)
			return found;
		EVT_HANDLE events[100]{};
		DWORD returned = 0;
		if (EvtNext(query, 100, events, INFINITE, 0, &returned))
		{
			for (DWORD i = 0; i < returned; i++)
			{
				DWORD used = 0, count = 0;
				EvtRender(NULL, events[i], EvtRenderEventXml, 0, NULL, &used, &count);
				if (GetLastError() == ERROR_INSUFFICIENT_BUFFER && used > 0)
				{
					std::vector<wchar_t> xml(used / sizeof(wchar_t) + 1, 0);
					if (EvtRender(NULL, events[i], EvtRenderEventXml, used, xml.data(), &used, &count))
					{
						std::wstring text = xml.data();
						size_t start = text.find(L"<Data Name='param5'>");
						if (start == std::wstring::npos)
							start = text.find(L"<Data Name=\"param5\">");
						if (start != std::wstring::npos)
						{
							start += 20;
							size_t end = text.find(L"<", start);
							if (end != std::wstring::npos && end > start)
							{
								std::string value = tools::narrow(text.substr(start, end - start));
								if (std::find(known.begin(), known.end(), value) == known.end() && std::find(found.begin(), found.end(), value) == found.end())
									found.push_back(value);
							}
						}
					}
				}
				EvtClose(events[i]);
			}
		}
		EvtClose(query);
		return found;
	}
	// The body of a web resource, empty when it cannot be read. Blocking.
	static std::string download(wchar_t const* url)
	{
		IStream* stream = nullptr;
		if (URLOpenBlockingStream(0, url, &stream, 0, 0) != S_OK || !stream)
			return {};
		std::string body;
		char buffer[4096];
		ULONG read = 0;
		HRESULT hr = S_OK;
		do
		{
			read = 0;
			hr = stream->Read(buffer, sizeof(buffer), &read);
			if (read > 0)
				body.append(buffer, read);
		} while (hr == S_OK && read > 0);
		stream->Release();
		return body;
	}
	std::vector<Contributor> FetchContributors()
	{
		std::vector<Contributor> contributors;
		try
		{
			nlohmann::json json = nlohmann::json::parse(download(CONTRIBUTORS_API_LINK));
			if (!json.is_array())
				return contributors;
			for (auto const& entry : json)
			{
				if (!entry.is_object() || !entry.value("login", nlohmann::json()).is_string())
					continue;
				if (entry.value("type", std::string()) == "Bot")
					continue;
				Contributor contributor;
				contributor.login = tools::widen(entry["login"].get<std::string>());
				if (entry.value("avatar_url", nlohmann::json()).is_string())
					contributor.avatar_url = tools::widen(entry["avatar_url"].get<std::string>());
				contributors.push_back(contributor);
			}
		}
		catch (std::exception const&) { contributors.clear(); }
		return contributors;
	}
	ReleaseInfo LatestRelease()
	{
		ReleaseInfo release;
		std::string body = download(VERSIONCHECKLINK);
		if (body.empty())
			return release;
		try
		{
			nlohmann::json json = nlohmann::json::parse(body);
			if (!json.is_object() || !json.value("tag_name", nlohmann::json()).is_string())
				return release;
			std::string tag = json["tag_name"].get<std::string>();
			std::vector<std::string> local = tools::stringsplit(tools::narrow(APP_VERSION), ".");
			std::vector<std::string> remote = tools::stringsplit(tag, "v.");
			if (local.size() < 3 || remote.size() < 3)
				return release;
			release.reachable = true;
			release.version = tools::widen(tag);
			for (int i = 0; i < 3; i++)
			{
				int l = atoi(local[i].c_str()), r = atoi(remote[i].c_str());
				if (r != l)
				{
					release.newer = r > l;
					break;
				}
			}
			if (json.value("body", nlohmann::json()).is_string())
				release.notes = tools::widen(json["body"].get<std::string>());
			if (json.value("assets", nlohmann::json()).is_array())
			{
				for (auto const& asset : json["assets"])
				{
					if (!asset.is_object() || !asset.value("browser_download_url", nlohmann::json()).is_string())
						continue;
					std::string url = asset["browser_download_url"].get<std::string>();
#if defined _M_ARM64
					if (tools::tolower(url).find("arm64") != std::string::npos)
#else
					if (tools::tolower(url).find("x64") != std::string::npos)
#endif
						release.download_url = tools::widen(url);
				}
			}
		}
		catch (std::exception const&) { release = ReleaseInfo(); }
		return release;
	}
	bool IsNewVersionAvailable()
	{
		return LatestRelease().newer;
	}
	bool DownloadAndRunInstaller(std::wstring const& url)
	{
		wchar_t temp[MAX_PATH]{};
		if (url.empty() || !GetTempPath(MAX_PATH, temp))
			return false;
		std::wstring installer = std::wstring(temp) + L"LGTVCinstaller." + std::to_wstring(time(0)) + L".msi";
		if (FAILED(URLDownloadToFile(NULL, url.c_str(), installer.c_str(), 0, NULL)))
			return false;
		std::wstring arguments = L"/i \"" + installer + L"\"";
		return (INT_PTR)ShellExecute(NULL, L"open", L"msiexec", arguments.c_str(), temp, SW_NORMAL) > 32;
	}
}
