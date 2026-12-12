// LGTV Companion.exe in the install folder: starts the configuration UI, which is installed with the
// Windows App Runtime it needs in the subfolder UI. The command line is passed on unchanged, so scripts
// and other programs that run "LGTV Companion.exe -poweron ..." keep working.
#include <windows.h>
#include <string>

namespace
{
	// The command line after the program name, exactly as it was given
	const wchar_t* argumentsOf(const wchar_t* command_line)
	{
		const wchar_t* p = command_line;
		if (*p == L'"')
		{
			p++;
			while (*p && *p != L'"')
				p++;
			if (*p == L'"')
				p++;
		}
		else
			while (*p && *p != L' ' && *p != L'\t')
				p++;
		while (*p == L' ' || *p == L'\t')
			p++;
		return p;
	}
	std::wstring folderOfThisProgram()
	{
		wchar_t buffer[MAX_PATH]{};
		DWORD length = GetModuleFileName(NULL, buffer, MAX_PATH);
		std::wstring path(buffer, length);
		return path.substr(0, path.find_last_of(L"\\/") + 1);
	}
}

int WINAPI wWinMain(HINSTANCE, HINSTANCE, PWSTR, int show)
{
	std::wstring ui = folderOfThisProgram() + L"UI\\LGTV Companion.exe";
	std::wstring arguments = argumentsOf(GetCommandLine());
	std::wstring command_line = L"\"" + ui + L"\"";
	if (!arguments.empty())
		command_line += L" " + arguments;

	STARTUPINFO startup = { sizeof(startup) };
	startup.dwFlags = STARTF_USESHOWWINDOW;
	startup.wShowWindow = (WORD)show;
	PROCESS_INFORMATION process{};
	// the window of the UI may come to the front, as if the user had started it directly
	AllowSetForegroundWindow(ASFW_ANY);
	if (!CreateProcess(ui.c_str(), command_line.data(), NULL, NULL, FALSE, 0, NULL, NULL, &startup, &process))
	{
		std::wstring message = L"The LGTV Companion user interface could not be started:\n\n" + ui + L"\n\nPlease reinstall the application.";
		MessageBox(NULL, message.c_str(), L"LGTV Companion", MB_OK | MB_ICONERROR);
		return 1;
	}
	CloseHandle(process.hThread);

	// A command (-poweron, -idle, ...) runs to its end, so that callers that wait for this program and
	// read its exit code see the result. Opening the window, also to show the updates, does not wait.
	DWORD exit_code = 0;
	if (!arguments.empty() && _wcsicmp(arguments.c_str(), L"-updates") != 0)
	{
		WaitForSingleObject(process.hProcess, INFINITE);
		GetExitCodeProcess(process.hProcess, &exit_code);
	}
	CloseHandle(process.hProcess);
	return (int)exit_code;
}
