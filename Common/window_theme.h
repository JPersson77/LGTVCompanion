#pragma once
// Makes a plain Win32 dialog look like the WinUI configuration UI and follow the light or dark
// app theme of Windows: title bar, background, text colour, control theme, the system UI font,
// text boxes drawn as rounded cards and push buttons drawn like WinUI buttons.
#include <Windows.h>
#include <CommCtrl.h>
#include <dwmapi.h>
#include <uxtheme.h>

#pragma comment(lib, "dwmapi.lib")
#pragma comment(lib, "uxtheme.lib")
#pragma comment(lib, "comctl32.lib")

namespace window_theme
{
	struct Theme
	{
		bool dark = false;
		COLORREF background = 0x00ffffff;
		COLORREF text = 0x00000000;
		COLORREF card = 0x00ffffff;			// fill of a card (a text box)
		COLORREF card_border = 0x00e5e5e5;
		COLORREF link = 0x00b85f00;
		HBRUSH brush = NULL;				// window background
		HBRUSH card_brush = NULL;
		HFONT font = NULL;
	};

	// How a push button is drawn: a standard button, the accent (primary) button or a link
	enum class ButtonKind { Standard = 0, Accent = 1, Link = 2 };
	constexpr wchar_t BUTTON_KIND_PROPERTY[] = L"window_theme.kind";
	constexpr wchar_t BUTTON_HOVER_PROPERTY[] = L"window_theme.hover";
	constexpr wchar_t BUTTON_GITHUB_PROPERTY[] = L"window_theme.github";

	// The outline of the GitHub mark on a 1024 x 1024 grid
	constexpr POINT GITHUB_MARK[] = {
		{512,0}, {409,10}, {313,40}, {226,87}, {150,150}, {87,226}, {40,313}, {10,409}, {0,512}, {7,595}, {26,674}, {57,747},
		{99,814}, {150,874}, {210,925}, {277,967}, {350,998}, {359,999}, {366,998}, {372,996}, {377,992}, {381,988}, {383,984}, {385,979},
		{385,973}, {385,968}, {385,959}, {385,949}, {385,937}, {385,924}, {385,909}, {385,894}, {385,878}, {341,883}, {305,883}, {276,877},
		{254,868}, {238,856}, {226,843}, {218,830}, {212,818}, {209,811}, {205,802}, {199,792}, {192,781}, {185,770}, {177,760}, {168,752},
		{160,746}, {153,741}, {146,736}, {141,731}, {137,725}, {136,720}, {139,716}, {146,713}, {159,712}, {174,713}, {187,717}, {199,724},
		{210,732}, {220,741}, {227,749}, {234,757}, {238,764}, {257,789}, {277,805}, {298,815}, {319,819}, {339,819}, {358,816}, {374,812},
		{387,806}, {389,794}, {392,783}, {396,773}, {400,764}, {404,756}, {409,749}, {414,743}, {420,738}, {377,731}, {335,721}, {296,704},
		{261,680}, {231,648}, {207,605}, {192,552}, {187,485}, {188,465}, {190,445}, {195,427}, {201,409}, {208,392}, {217,376}, {228,361},
		{239,348}, {237,341}, {234,331}, {231,318}, {229,301}, {229,282}, {231,261}, {236,237}, {244,212}, {247,211}, {253,211}, {263,211},
		{278,213}, {298,219}, {322,228}, {351,243}, {385,264}, {401,260}, {416,257}, {432,254}, {448,251}, {464,249}, {481,248}, {497,247},
		{513,247}, {530,247}, {546,248}, {562,249}, {578,251}, {594,254}, {610,257}, {626,260}, {641,264}, {675,243}, {705,228}, {729,218},
		{748,213}, {763,211}, {774,211}, {780,211}, {782,212}, {791,237}, {795,261}, {797,282}, {797,301}, {795,318}, {793,331}, {790,341},
		{787,348}, {799,361}, {809,376}, {818,392}, {826,409}, {832,426}, {836,445}, {839,465}, {840,485}, {834,552}, {819,606}, {796,648},
		{766,680}, {730,704}, {691,721}, {649,731}, {606,738}, {613,745}, {619,753}, {625,762}, {630,773}, {635,786}, {638,800}, {640,815},
		{641,833}, {641,858}, {641,881}, {640,903}, {640,922}, {640,939}, {640,954}, {640,965}, {640,973}, {640,979}, {642,984}, {644,988},
		{648,993}, {653,996}, {659,998}, {666,999}, {675,998}, {690,992}, {705,987}, {720,980}, {734,974}, {749,966}, {763,959}, {776,951},
		{790,942}, {803,933}, {816,924}, {829,914}, {841,904}, {853,894}, {865,883}, {876,872}, {887,860}, {898,849}, {908,836}, {918,824},
		{928,811}, {937,798}, {946,784}, {954,771}, {962,757}, {969,743}, {976,728}, {983,714}, {989,699}, {994,684}, {999,669}, {1004,654},
		{1008,638}, {1012,623}, {1015,607}, {1018,591}, {1020,576}, {1022,560}, {1023,544}, {1024,528}, {1024,512}, {1014,409}, {984,313}, {937,226},
		{874,150}, {798,87}, {711,40}, {615,10}, {512,0},
	};
	// Draws the GitHub mark in the given colour on a background of the given colour.
	// It is drawn four times larger and scaled down, which smooths its edges.
	inline void drawGitHubMark(HDC hdc, int x, int y, int size, COLORREF color, COLORREF background)
	{
		const int large = size * 4;
		const int count = (int)(sizeof(GITHUB_MARK) / sizeof(GITHUB_MARK[0]));
		HDC memory = CreateCompatibleDC(hdc);
		HBITMAP bitmap = CreateCompatibleBitmap(hdc, large, large);
		HGDIOBJ old_bitmap = SelectObject(memory, bitmap);
		RECT all = { 0, 0, large, large };
		HBRUSH back = CreateSolidBrush(background);
		FillRect(memory, &all, back);
		DeleteObject(back);

		POINT points[sizeof(GITHUB_MARK) / sizeof(GITHUB_MARK[0])];
		for (int i = 0; i < count; i++)
		{
			points[i].x = GITHUB_MARK[i].x * large / 1024;
			points[i].y = GITHUB_MARK[i].y * large / 1024;
		}
		HBRUSH fill = CreateSolidBrush(color);
		HGDIOBJ old_brush = SelectObject(memory, fill);
		HGDIOBJ old_pen = SelectObject(memory, GetStockObject(NULL_PEN));
		SetPolyFillMode(memory, WINDING);
		Polygon(memory, points, count);
		SelectObject(memory, old_pen);
		SelectObject(memory, old_brush);
		DeleteObject(fill);

		int old_mode = SetStretchBltMode(hdc, HALFTONE);
		SetBrushOrgEx(hdc, 0, 0, NULL);
		StretchBlt(hdc, x, y, size, size, memory, 0, 0, large, large, SRCCOPY);
		SetStretchBltMode(hdc, old_mode);
		SelectObject(memory, old_bitmap);
		DeleteObject(bitmap);
		DeleteDC(memory);
	}
	// Shows the GitHub mark in front of the caption of a push button
	inline void setButtonGitHubMark(HWND button)
	{
		SetProp(button, BUTTON_GITHUB_PROPERTY, (HANDLE)1);
		InvalidateRect(button, NULL, FALSE);
	}

	inline void setButtonKind(HWND button, ButtonKind kind)
	{
		SetProp(button, BUTTON_KIND_PROPERTY, (HANDLE)(INT_PTR)kind);
		InvalidateRect(button, NULL, FALSE);
	}
	// Tracks the pointer over a push button, so that it can be drawn hovered
	inline LRESULT CALLBACK buttonSubclass(HWND button, UINT message, WPARAM wParam, LPARAM lParam, UINT_PTR id, DWORD_PTR)
	{
		switch (message)
		{
		case WM_MOUSEMOVE:
			if (!GetProp(button, BUTTON_HOVER_PROPERTY))
			{
				SetProp(button, BUTTON_HOVER_PROPERTY, (HANDLE)1);
				TRACKMOUSEEVENT track = { sizeof(track), TME_LEAVE, button, 0 };
				TrackMouseEvent(&track);
				InvalidateRect(button, NULL, FALSE);
			}
			break;
		case WM_MOUSELEAVE:
			RemoveProp(button, BUTTON_HOVER_PROPERTY);
			InvalidateRect(button, NULL, FALSE);
			break;
		case WM_ENABLE:
			InvalidateRect(button, NULL, FALSE);
			break;
		case WM_ERASEBKGND:
			return 1;
		case WM_NCDESTROY:
			RemoveProp(button, BUTTON_HOVER_PROPERTY);
			RemoveProp(button, BUTTON_KIND_PROPERTY);
			RemoveProp(button, BUTTON_GITHUB_PROPERTY);
			RemoveWindowSubclass(button, buttonSubclass, id);
			break;
		default:break;
		}
		return DefSubclassProc(button, message, wParam, lParam);
	}

	// True when Windows is set to the dark app mode
	inline bool appsUseDarkTheme()
	{
		DWORD light = 1, size = sizeof(light);
		if (RegGetValue(HKEY_CURRENT_USER, L"Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize",
			L"AppsUseLightTheme", RRF_RT_REG_DWORD, NULL, &light, &size) != ERROR_SUCCESS)
			return false;
		return light == 0;
	}

	// Colours, background brush and font for the current Windows theme. Release with destroy().
	inline Theme create()
	{
		Theme theme;
		theme.dark = appsUseDarkTheme();
		theme.background = theme.dark ? 0x00202020 : 0x00f3f3f3;
		theme.text = theme.dark ? 0x00ffffff : 0x001a1a1a;
		theme.card = theme.dark ? 0x002b2b2b : 0x00fbfbfb;
		theme.card_border = theme.dark ? 0x001d1d1d : 0x00e5e5e5;
		theme.link = theme.dark ? 0x00ffcd60 : 0x00b85f00;
		theme.brush = CreateSolidBrush(theme.background);
		theme.card_brush = CreateSolidBrush(theme.card);
		NONCLIENTMETRICS metrics = { sizeof(metrics) };
		if (SystemParametersInfo(SPI_GETNONCLIENTMETRICS, sizeof(metrics), &metrics, 0))
			theme.font = CreateFontIndirect(&metrics.lfMessageFont);
		return theme;
	}
	inline void destroy(Theme& theme)
	{
		if (theme.brush) DeleteObject(theme.brush);
		if (theme.card_brush) DeleteObject(theme.card_brush);
		theme.card_brush = NULL;
		if (theme.font) DeleteObject(theme.font);
		theme.brush = NULL;
		theme.font = NULL;
	}

	// Applies the theme to a dialog and its controls. Call it from WM_INITDIALOG.
	inline void apply(HWND hWnd, Theme const& theme)
	{
		BOOL dark = theme.dark;
		DwmSetWindowAttribute(hWnd, 20 /*DWMWA_USE_IMMERSIVE_DARK_MODE*/, &dark, sizeof(dark));
		DwmSetWindowAttribute(hWnd, 35 /*DWMWA_CAPTION_COLOR, Windows 11*/, &theme.background, sizeof(theme.background));
		EnumChildWindows(hWnd, [](HWND child, LPARAM param) -> BOOL
			{
				Theme const* theme = (Theme const*)param;
				if (theme->font)
					SendMessage(child, WM_SETFONT, (WPARAM)theme->font, MAKELPARAM(TRUE, 0));
				if (theme->dark)
					SetWindowTheme(child, L"DarkMode_Explorer", NULL);
				// a text box has no border of its own: paintCard() draws the card around it
				wchar_t name[16] = {};
				GetClassName(child, name, 16);
				if (_wcsicmp(name, L"Edit") == 0)
				{
					SetWindowLongPtr(child, GWL_STYLE, GetWindowLongPtr(child, GWL_STYLE) & ~WS_BORDER);
					SetWindowLongPtr(child, GWL_EXSTYLE, GetWindowLongPtr(child, GWL_EXSTYLE) & ~(WS_EX_CLIENTEDGE | WS_EX_STATICEDGE));
					SetWindowPos(child, NULL, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_FRAMECHANGED);
				}
				// a push button is drawn by onDrawItem()
				LONG_PTR type = GetWindowLongPtr(child, GWL_STYLE) & BS_TYPEMASK;
				if (_wcsicmp(name, L"Button") == 0 && (type == BS_PUSHBUTTON || type == BS_DEFPUSHBUTTON))
				{
					SetWindowLongPtr(child, GWL_STYLE, (GetWindowLongPtr(child, GWL_STYLE) & ~BS_TYPEMASK) | BS_OWNERDRAW);
					SetWindowSubclass(child, buttonSubclass, 1, 0);
				}
				return TRUE;
			}, (LPARAM)&theme);
	}

	// The answer to WM_CTLCOLORSTATIC, WM_CTLCOLOREDIT and WM_CTLCOLORBTN (lParam is the control)
	inline INT_PTR onCtlColor(HDC hdc, HWND control, Theme const& theme)
	{
		wchar_t name[16] = {};
		GetClassName(control, name, 16);
		bool card = _wcsicmp(name, L"Edit") == 0;
		SetTextColor(hdc, theme.text);
		SetBkColor(hdc, card ? theme.card : theme.background);
		SetBkMode(hdc, TRANSPARENT);
		return (INT_PTR)(card ? theme.card_brush : theme.brush);
	}

	// The same answer for a label that sits inside a card
	inline INT_PTR onCardCtlColor(HDC hdc, Theme const& theme)
	{
		SetTextColor(hdc, theme.text);
		SetBkColor(hdc, theme.card);
		SetBkMode(hdc, TRANSPARENT);
		return (INT_PTR)theme.card_brush;
	}

	// Places a text box inside a card, leaving room for the border and some padding
	inline void placeInCard(HWND edit, RECT const& card, int padding_x, int padding_y)
	{
		SetWindowPos(edit, NULL, card.left + padding_x, card.top + padding_y,
			card.right - card.left - 2 * padding_x, card.bottom - card.top - 2 * padding_y, SWP_NOZORDER);
	}
	// Draws the rounded card behind a text box. Call it from WM_PAINT after filling the background.
	inline void paintCard(HDC hdc, RECT const& card, Theme const& theme)
	{
		HPEN pen = CreatePen(PS_SOLID, 1, theme.card_border);
		HGDIOBJ old_pen = SelectObject(hdc, pen);
		HGDIOBJ old_brush = SelectObject(hdc, theme.card_brush);
		RoundRect(hdc, card.left, card.top, card.right, card.bottom, 8, 8);
		SelectObject(hdc, old_brush);
		SelectObject(hdc, old_pen);
		DeleteObject(pen);
	}
	// Draws a push button like a WinUI button. Call it from WM_DRAWITEM; true when it drew the button.
	inline bool onDrawItem(LPARAM lParam, Theme const& theme)
	{
		DRAWITEMSTRUCT* item = (DRAWITEMSTRUCT*)lParam;
		if (!item || item->CtlType != ODT_BUTTON)
			return false;
		ButtonKind kind = (ButtonKind)(INT_PTR)GetProp(item->hwndItem, BUTTON_KIND_PROPERTY);
		bool disabled = (item->itemState & ODS_DISABLED) != 0;
		bool pressed = (item->itemState & ODS_SELECTED) != 0;
		bool hover = GetProp(item->hwndItem, BUTTON_HOVER_PROPERTY) != NULL;

		// fill, border and text for the three states of each kind, as COLORREF (0x00bbggrr)
		COLORREF fill, border, text;
		if (kind == ButtonKind::Accent)
		{
			if (theme.dark)
				fill = disabled ? 0x00434343 : pressed ? 0x00e0b556 : hover ? 0x00f0c15b : 0x00ffcd60;
			else
				fill = disabled ? 0x00bfbfbf : pressed ? 0x00c77f33 : hover ? 0x00c06f1a : 0x00b85f00;
			text = disabled ? (theme.dark ? 0x008a8a8a : 0x00ffffff) : (theme.dark ? 0x00000000 : 0x00ffffff);
			border = fill;
		}
		else if (kind == ButtonKind::Link)
		{
			if (theme.dark)
				fill = disabled ? theme.background : pressed ? 0x00272727 : hover ? 0x002d2d2d : theme.background;
			else
				fill = disabled ? theme.background : pressed ? 0x00e0e0e0 : hover ? 0x00eaeaea : theme.background;
			text = disabled ? (theme.dark ? 0x00787878 : 0x00a0a0a0) : theme.link;
			border = fill;
		}
		else
		{
			if (theme.dark)
				fill = disabled ? 0x002a2a2a : pressed ? 0x00272727 : hover ? 0x00323232 : 0x002d2d2d;
			else
				fill = disabled ? 0x00f5f5f5 : pressed ? 0x00f0f0f0 : hover ? 0x00f6f6f6 : 0x00fbfbfb;
			text = disabled ? (theme.dark ? 0x00787878 : 0x00a0a0a0) : theme.text;
			border = theme.dark ? 0x00353535 : 0x00e5e5e5;
		}

		HDC hdc = item->hDC;
		RECT rect = item->rcItem;
		FillRect(hdc, &rect, theme.brush);
		HPEN pen = CreatePen(PS_SOLID, 1, border);
		HBRUSH brush = CreateSolidBrush(fill);
		HGDIOBJ old_pen = SelectObject(hdc, pen);
		HGDIOBJ old_brush = SelectObject(hdc, brush);
		RoundRect(hdc, rect.left, rect.top, rect.right, rect.bottom, 8, 8);
		SelectObject(hdc, old_brush);
		SelectObject(hdc, old_pen);
		DeleteObject(brush);
		DeleteObject(pen);

		wchar_t caption[128] = {};
		GetWindowText(item->hwndItem, caption, 128);
		HGDIOBJ old_font = theme.font ? SelectObject(hdc, theme.font) : NULL;
		SetBkMode(hdc, TRANSPARENT);
		SetTextColor(hdc, text);
		if (GetProp(item->hwndItem, BUTTON_GITHUB_PROPERTY))
		{
			// the mark and the caption, centred together
			const int mark = 16, gap = 7;
			RECT measure = { 0, 0, 0, 0 };
			DrawText(hdc, caption, -1, &measure, DT_CALCRECT | DT_SINGLELINE);
			int left = rect.left + ((rect.right - rect.left) - (mark + gap + measure.right)) / 2;
			if (left < rect.left + 4)
				left = rect.left + 4;
			drawGitHubMark(hdc, left, rect.top + ((rect.bottom - rect.top) - mark) / 2, mark, text, fill);
			RECT label = { left + mark + gap, rect.top, rect.right, rect.bottom };
			DrawText(hdc, caption, -1, &label, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
		}
		else
			DrawText(hdc, caption, -1, &rect, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
		if (old_font)
			SelectObject(hdc, old_font);
		if ((item->itemState & ODS_FOCUS) && !(item->itemState & ODS_NOFOCUSRECT))
		{
			InflateRect(&rect, -3, -3);
			DrawFocusRect(hdc, &rect);
		}
		return true;
	}
}
