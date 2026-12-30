#pragma once
#include <Windows.h>
#include <string>
#include <vector>
#include <cfgmgr32.h>
#include <unordered_map>
#include <unordered_set>
#include <set>
#include <array>

struct DisplayInfo;
struct ControllerInfo;

LRESULT CALLBACK			WndProc(HWND, UINT, WPARAM, LPARAM);

void						closeExistingProcess(void);
void						communicateWithService(std::wstring, bool);
void						log(std::wstring input);
std::vector<DisplayInfo>	queryDisplays();
static BOOL	CALLBACK		meproc(HMONITOR hMon, HDC hdc, LPRECT lprcMonitor, LPARAM pData);
bool						checkDisplayTopology(void);
bool						queryAvailableTargets(std::vector<std::string>& device_paths);
int							verifyTopology();
DWORD						checkRemoteStreamingProcesses(void);
void						remoteStreamingEvent(DWORD dwType);
DWORD						sunshine_CheckLog(std::string);
DWORD						sunshine_ConnectFlag(size_t, bool);
std::string					sunshine_GetActiveLogFile(std::string);
std::string					sunshine_GetConfVal(std::string, std::string);
std::vector<std::string>	sunshine_GetLogFiles();
void						ipcCallback(std::wstring, LPVOID);
bool						isWindowElevated(HWND);

bool						isFullscreenApplicationRunning(void);
void						workaroundFalseFullscreenWindows(void);
static BOOL	CALLBACK		enumWindowsProc(HWND hWnd, LPARAM lParam);
void						setMainTimer(DWORD delay);
void						setUserActive();
void						recordActivity(DWORD tick, const std::wstring& source);

bool						rawInput_RegisterDevices(HWND);
void						rawInput_AddRegistration(std::vector<RAWINPUTDEVICE>& devices, std::unordered_set<DWORD>& registered, USHORT usagePage, USHORT usage, DWORD flags, HWND hwnd);
bool						rawInput_AddToCache(const std::wstring& devicePath, HANDLE rawInputDevice);
void						rawInput_ClearCache();
std::wstring				rawInput_GetDevicePath(HANDLE rawInputDevice);
void						rawInput_SetControllerActivity(const ControllerInfo& cache, DWORD tick_now, const std::wstring& trigger);
bool						rawInput_ValveVendorReportIsUserActivity(ControllerInfo& cache, const RAWHID& hid, std::wstring& trigger);
void						rawInput_LogUnknownValveReports(ControllerInfo& cache, DWORD reportSize, DWORD tick_now);
std::wstring				rawInput_FormatAxisRelativeChange(const std::wstring& axis, int change);
std::wstring				rawInput_FormatUsage(USHORT usagePage, USHORT usage);
bool						rawInput_GetHidInfo(HANDLE rawInputDevice, RID_DEVICE_INFO_HID& hid);
std::wstring				rawInput_GetNodeName(DEVINST node);
std::wstring				rawInput_LookUpProductName(const std::wstring& devicePath, DWORD vendorId);
std::wstring				rawInput_GetDeviceDescription(const std::wstring& devicePath, DWORD vendorId, DWORD productId);
int							rawInput_ReadInt16(const BYTE* data);
bool						rawInput_TritonStateChanged(const BYTE* previous, const BYTE* current, bool padsShifted, std::wstring& trigger);
bool						rawInput_IsTritonStatusReport(BYTE reportId);


