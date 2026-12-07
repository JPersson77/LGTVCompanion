#include "pch.h"
#include "DeviceScanner.h"
#include "../Common/tools.h"
#include <SetupAPI.h>
#include <initguid.h>
#include <devpkey.h>
#include <functiondiscoverykeys.h>
#include <iomanip>
#include <sstream>

namespace
{
	bool readProperty(HDEVINFO set, SP_DEVINFO_DATA& data, const DEVPROPKEY* key, DWORD minimum_size, std::vector<BYTE>& value)
	{
		DEVPROPTYPE type = 0;
		DWORD size = 0;
		SetupDiGetDeviceProperty(set, &data, key, &type, nullptr, 0, &size, 0);
		if (size < minimum_size)
			return false;
		value.assign(size + sizeof(wchar_t), 0);
		return SetupDiGetDeviceProperty(set, &data, key, &type, value.data(), size, nullptr, 0) != 0;
	}
}

namespace scanner
{
	Result Scan(Preferences& prefs, bool replace)
	{
		Result result;
		HDEVINFO set = SetupDiGetClassDevs(NULL, NULL, NULL, DIGCF_ALLCLASSES);
		if (set == INVALID_HANDLE_VALUE)
			return result;

		SP_DEVINFO_DATA data{};
		data.cbSize = sizeof(SP_DEVINFO_DATA);
		for (DWORD index = 0; SetupDiEnumDeviceInfo(set, index, &data); index++)
		{
			std::vector<BYTE> name_buffer, ip_buffer, mac_buffer;
			if (!readProperty(set, data, &DEVPKEY_Device_FriendlyName, 3, name_buffer))
				continue;
			std::wstring friendly_name = (PWCHAR)name_buffer.data();
			if (friendly_name.find(L"[LG]") == std::wstring::npos)
				continue;
			if (!readProperty(set, data, (const DEVPROPKEY*)&PKEY_PNPX_IpAddress, 3, ip_buffer))
				continue;
			if (!readProperty(set, data, (const DEVPROPKEY*)&PKEY_PNPX_PhysicalAddress, 6, mac_buffer))
				continue;

			std::string ip = tools::narrow((PWCHAR)ip_buffer.data());
			std::stringstream stream;
			stream << std::hex << std::uppercase << std::setfill('0');
			for (int i = 0; i < 6; i++)
			{
				stream << std::setw(2) << static_cast<unsigned>(mac_buffer[i]);
				if (i < 5)
					stream << ":";
			}
			std::string mac = stream.str();

			if (replace)
			{
				prefs.devices_.clear();
				replace = false;
				result.changed = true;
			}
			bool exists = false;
			for (auto& device : prefs.devices_)
				for (auto& known_mac : device.mac_addresses)
					if (known_mac == mac)
					{
						if (device.ip != ip)
						{
							device.ip = ip;
							result.changed = true;
						}
						exists = true;
					}
			if (exists)
				continue;

			Device device;
			device.name = tools::narrow(friendly_name);
			const std::string prefix = "[LG] webOS TV ";
			if (device.name.find(prefix) == 0 && device.name.size() > 18)
				device.name.erase(0, prefix.length());
			device.ip = ip;
			device.mac_addresses.push_back(mac);
			device.subnet = tools::getSubnetMask(device.ip);
			device.wake_method = WOL_TYPE_AUTO;
			prefs.devices_.push_back(device);
			result.changed = true;
			result.added++;
		}
		SetupDiDestroyDeviceInfoList(set);
		return result;
	}
}
