#ifdef _WIN32
#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include <winhttp.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>

typedef struct {
    uint64_t total_ram_mb;
    uint64_t avail_ram_mb;
    uint64_t vram_mb;
    uint32_t cpu_threads;
    uint32_t is_nvidia_or_amd;
    char gpu_name[128];
} WinOptHardwareInfo;

/* Definición mínima ABI DXGI 1.1 para sondear GPU sin headers WDK pesados */
typedef struct {
    WCHAR Description[128];
    UINT VendorId;
    UINT DeviceId;
    UINT SubSysId;
    UINT Revision;
    SIZE_T DedicatedVideoMemory;
    SIZE_T DedicatedSystemMemory;
    SIZE_T SharedSystemMemory;
    LUID AdapterLuid;
    UINT Flags;
} MINI_DXGI_ADAPTER_DESC1;

typedef HRESULT (WINAPI *PFN_CreateDXGIFactory1)(REFIID riid, void** ppFactory);

static const GUID IID_IDXGIFactory1_local = {
    0x770aae78, 0xf26f, 0x4dba, {0xa8, 0x29, 0x25, 0x3c, 0x83, 0xd1, 0xb3, 0x87}
};
static const GUID GUID_HIGH_PERF = {
    0x8c5e7fda, 0xe8bf, 0x4a96, {0x9a, 0x85, 0xa6, 0xe2, 0x3a, 0x8c, 0x63, 0x5c}
};

/* Índices de vtable IDXGIFactory1 y IDXGIAdapter1 en C puro */
static HRESULT dxgi_factory_enum1(void* factory, UINT idx, void** adapter) {
    void** vtbl = *(void***)factory;
    typedef HRESULT (WINAPI *FnEnum)(void*, UINT, void**);
    return ((FnEnum)vtbl[12])(factory, idx, adapter);
}
static ULONG dxgi_release(void* iface) {
    void** vtbl = *(void***)iface;
    typedef ULONG (WINAPI *FnRel)(void*);
    return ((FnRel)vtbl[2])(iface);
}
static HRESULT dxgi_adapter_desc1(void* adapter, MINI_DXGI_ADAPTER_DESC1* desc) {
    void** vtbl = *(void***)adapter;
    typedef HRESULT (WINAPI *FnDesc)(void*, MINI_DXGI_ADAPTER_DESC1*);
    return ((FnDesc)vtbl[10])(adapter, desc);
}

uint32_t winopt_display_refresh_hz(void) {
    DEVMODEW dm;
    memset(&dm, 0, sizeof(dm));
    dm.dmSize = sizeof(dm);
    if (EnumDisplaySettingsW(NULL, ENUM_CURRENT_SETTINGS, &dm)) {
        if (dm.dmDisplayFrequency >= 30 && dm.dmDisplayFrequency <= 500) {
            return (uint32_t)dm.dmDisplayFrequency;
        }
    }
    return 60;
}

int winopt_probe_hardware(WinOptHardwareInfo* out) {
    if (!out) return 0;
    memset(out, 0, sizeof(*out));

    MEMORYSTATUSEX mem;
    mem.dwLength = sizeof(mem);
    if (GlobalMemoryStatusEx(&mem)) {
        out->total_ram_mb = (uint64_t)(mem.ullTotalPhys / (1024ULL * 1024ULL));
        out->avail_ram_mb = (uint64_t)(mem.ullAvailPhys / (1024ULL * 1024ULL));
    }

    SYSTEM_INFO si;
    GetSystemInfo(&si);
    out->cpu_threads = si.dwNumberOfProcessors > 0 ? si.dwNumberOfProcessors : 2;

    HMODULE dxgi = LoadLibraryW(L"dxgi.dll");
    if (dxgi) {
        PFN_CreateDXGIFactory1 pCreate =
            (PFN_CreateDXGIFactory1)(void*)GetProcAddress(dxgi, "CreateDXGIFactory1");
        void* factory = NULL;
        if (pCreate && SUCCEEDED(pCreate(&IID_IDXGIFactory1_local, &factory)) && factory) {
            void* best_adapter = NULL;
            SIZE_T best_vram = 0;
            MINI_DXGI_ADAPTER_DESC1 best_desc;
            memset(&best_desc, 0, sizeof(best_desc));

            for (UINT i = 0; i < 6; ++i) {
                void* adapter = NULL;
                if (FAILED(dxgi_factory_enum1(factory, i, &adapter)) || !adapter) break;
                MINI_DXGI_ADAPTER_DESC1 desc;
                memset(&desc, 0, sizeof(desc));
                if (SUCCEEDED(dxgi_adapter_desc1(adapter, &desc))) {
                    /* Evitar adaptador WARP de software (0x1414) si hay hardware real */
                    if (desc.VendorId != 0x1414 &&
                        (!best_adapter || desc.DedicatedVideoMemory >= best_vram)) {
                        if (best_adapter) dxgi_release(best_adapter);
                        best_adapter = adapter;
                        best_vram = desc.DedicatedVideoMemory;
                        best_desc = desc;
                        continue;
                    }
                }
                dxgi_release(adapter);
            }

            if (best_adapter) {
                out->vram_mb = (uint64_t)(best_vram / (1024ULL * 1024ULL));
                out->is_nvidia_or_amd = (best_desc.VendorId == 0x10DE || best_desc.VendorId == 0x1002) ? 1U : 0U;
                WideCharToMultiByte(CP_UTF8, 0, best_desc.Description, -1, out->gpu_name, sizeof(out->gpu_name), NULL, NULL);
                dxgi_release(best_adapter);
            }
            dxgi_release(factory);
        }
        FreeLibrary(dxgi);
    }

    if (out->gpu_name[0] == '\0') {
        snprintf(out->gpu_name, sizeof(out->gpu_name), "GPU Estándar DXGI");
    }
    return 1;
}

typedef DWORD (WINAPI *PFN_PowerGetActiveScheme)(HKEY, GUID**);
typedef DWORD (WINAPI *PFN_PowerSetActiveScheme)(HKEY, const GUID*);

int winopt_enable_high_perf_power(uint8_t prev_guid_16[16]) {
    if (!prev_guid_16) return 0;
    HMODULE powr = LoadLibraryW(L"powrprof.dll");
    if (!powr) return 0;

    PFN_PowerGetActiveScheme pGet = (PFN_PowerGetActiveScheme)(void*)GetProcAddress(powr, "PowerGetActiveScheme");
    PFN_PowerSetActiveScheme pSet = (PFN_PowerSetActiveScheme)(void*)GetProcAddress(powr, "PowerSetActiveScheme");
    int ok = 0;
    if (pGet && pSet) {
        GUID* active = NULL;
        if (pGet(NULL, &active) == 0 && active) {
            memcpy(prev_guid_16, active, 16);
            LocalFree(active);
            if (pSet(NULL, &GUID_HIGH_PERF) == 0) {
                ok = 1;
            }
        }
    }
    FreeLibrary(powr);
    return ok;
}

int winopt_restore_power_plan(const uint8_t prev_guid_16[16]) {
    if (!prev_guid_16) return 0;
    HMODULE powr = LoadLibraryW(L"powrprof.dll");
    if (!powr) return 0;

    PFN_PowerSetActiveScheme pSet = (PFN_PowerSetActiveScheme)(void*)GetProcAddress(powr, "PowerSetActiveScheme");
    int ok = 0;
    if (pSet) {
        GUID prev;
        memcpy(&prev, prev_guid_16, 16);
        if (pSet(NULL, &prev) == 0) ok = 1;
    }
    FreeLibrary(powr);
    return ok;
}

int winopt_set_gpu_high_perf_hkcu(const uint16_t* exe_path_w) {
    if (!exe_path_w || exe_path_w[0] == 0) return 0;
    HKEY key = NULL;
    LONG rc = RegCreateKeyExW(
        HKEY_CURRENT_USER,
        L"Software\\Microsoft\\DirectX\\UserGpuPreferences",
        0, NULL, 0, KEY_SET_VALUE, NULL, &key, NULL
    );
    if (rc != ERROR_SUCCESS || !key) return 0;

    const WCHAR val[] = L"GpuPreference=2;";
    rc = RegSetValueExW(key, (LPCWSTR)exe_path_w, 0, REG_SZ, (const BYTE*)val, sizeof(val));
    RegCloseKey(key);
    return rc == ERROR_SUCCESS ? 1 : 0;
}

int winopt_http_get_https(
    const uint16_t* host_w,
    uint16_t port,
    const uint16_t* path_w,
    const uint16_t* user_agent_w,
    char* out_buf,
    int out_cap,
    int* out_len
) {
    if (!host_w || !path_w || !out_buf || out_cap <= 1) return 0;
    if (out_len) *out_len = 0;

    LPCWSTR ua = (user_agent_w && user_agent_w[0] != 0)
        ? (LPCWSTR)user_agent_w
        : L"ReloadedLauncher/1.1.1";

    HINTERNET hSession = WinHttpOpen(
        ua,
        WINHTTP_ACCESS_TYPE_DEFAULT_PROXY,
        WINHTTP_NO_PROXY_NAME,
        WINHTTP_NO_PROXY_BYPASS,
        0
    );
    if (!hSession) return 0;

    WinHttpSetTimeouts(hSession, 4000, 5000, 6000, 10000);
    HINTERNET hConnect = WinHttpConnect(hSession, (LPCWSTR)host_w, (INTERNET_PORT)port, 0);
    if (!hConnect) {
        WinHttpCloseHandle(hSession);
        return 0;
    }

    DWORD flags = (port == 443) ? WINHTTP_FLAG_SECURE : 0;
    HINTERNET hRequest = WinHttpOpenRequest(
        hConnect, L"GET", (LPCWSTR)path_w,
        NULL, WINHTTP_NO_REFERER, WINHTTP_DEFAULT_ACCEPT_TYPES, flags
    );
    if (!hRequest) {
        WinHttpCloseHandle(hConnect);
        WinHttpCloseHandle(hSession);
        return 0;
    }

    int ok = 0;
    if (WinHttpSendRequest(hRequest, WINHTTP_NO_ADDITIONAL_HEADERS, 0, WINHTTP_NO_REQUEST_DATA, 0, 0, 0) &&
        WinHttpReceiveResponse(hRequest, NULL)) {
        DWORD status = 0;
        DWORD status_sz = sizeof(status);
        WinHttpQueryHeaders(
            hRequest,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            WINHTTP_HEADER_NAME_BY_INDEX,
            &status, &status_sz, WINHTTP_NO_HEADER_INDEX
        );
        if (status >= 200 && status < 300) {
            int total = 0;
            int io_failed = 0;
            DWORD avail = 0;
            while (WinHttpQueryDataAvailable(hRequest, &avail)) {
                if (avail == 0) {
                    ok = 1;
                    break;
                }
                int remaining = out_cap - 1 - total;
                if (remaining <= 0 || avail > (DWORD)remaining) {
                    ok = -2;
                    io_failed = 1;
                    break;
                }
                DWORD to_read = avail;
                DWORD read_now = 0;
                if (!WinHttpReadData(hRequest, out_buf + total, to_read, &read_now)) {
                    io_failed = 1;
                    break;
                }
                if (read_now == 0) {
                    ok = 1;
                    break;
                }
                total += (int)read_now;
            }
            if (!io_failed && ok == 0) {
                ok = 0;
            }
            if (ok == 1) {
                out_buf[total] = '\0';
                if (out_len) *out_len = total;
            } else {
                out_buf[0] = '\0';
                if (out_len) *out_len = 0;
            }
        }
    }

    WinHttpCloseHandle(hRequest);
    WinHttpCloseHandle(hConnect);
    WinHttpCloseHandle(hSession);
    return ok;
}

int winopt_http_download_to_file(
    const uint16_t* host_w,
    uint16_t port,
    const uint16_t* path_w,
    const uint16_t* out_path_w,
    const uint16_t* user_agent_w,
    uint64_t max_bytes,
    const volatile uint8_t* cancel_flag,
    uint64_t* out_written
) {
    if (!host_w || !path_w || !out_path_w || out_path_w[0] == 0) return 0;
    if (out_written) *out_written = 0;

    LPCWSTR ua = (user_agent_w && user_agent_w[0] != 0)
        ? (LPCWSTR)user_agent_w
        : L"ReloadedLauncher/1.1.1";

    HINTERNET hSession = WinHttpOpen(
        ua,
        WINHTTP_ACCESS_TYPE_DEFAULT_PROXY,
        WINHTTP_NO_PROXY_NAME,
        WINHTTP_NO_PROXY_BYPASS,
        0
    );
    if (!hSession) return 0;

    WinHttpSetTimeouts(hSession, 5000, 8000, 10000, 30000);
    HINTERNET hConnect = WinHttpConnect(hSession, (LPCWSTR)host_w, (INTERNET_PORT)port, 0);
    if (!hConnect) {
        WinHttpCloseHandle(hSession);
        return 0;
    }

    DWORD flags = (port == 443) ? WINHTTP_FLAG_SECURE : 0;
    HINTERNET hRequest = WinHttpOpenRequest(
        hConnect, L"GET", (LPCWSTR)path_w,
        NULL, WINHTTP_NO_REFERER, WINHTTP_DEFAULT_ACCEPT_TYPES, flags
    );
    if (!hRequest) {
        WinHttpCloseHandle(hConnect);
        WinHttpCloseHandle(hSession);
        return 0;
    }

    int rc = 0;
    if (WinHttpSendRequest(hRequest, WINHTTP_NO_ADDITIONAL_HEADERS, 0, WINHTTP_NO_REQUEST_DATA, 0, 0, 0) &&
        WinHttpReceiveResponse(hRequest, NULL)) {
        DWORD status = 0;
        DWORD status_sz = sizeof(status);
        WinHttpQueryHeaders(
            hRequest,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            WINHTTP_HEADER_NAME_BY_INDEX,
            &status, &status_sz, WINHTTP_NO_HEADER_INDEX
        );
        if (status >= 200 && status < 300) {
            HANDLE hFile = CreateFileW(
                (LPCWSTR)out_path_w,
                GENERIC_WRITE,
                0,
                NULL,
                CREATE_ALWAYS,
                FILE_ATTRIBUTE_NORMAL,
                NULL
            );
            if (hFile == INVALID_HANDLE_VALUE) {
                rc = -4;
            } else {
                uint8_t chunk[32768];
                uint64_t total = 0;
                DWORD avail = 0;
                int finished = 1;
                while (WinHttpQueryDataAvailable(hRequest, &avail)) {
                    if (cancel_flag && *cancel_flag != 0) {
                        rc = -3;
                        finished = 0;
                        break;
                    }
                    if (avail == 0) {
                        break;
                    }
                    while (avail > 0) {
                        if (cancel_flag && *cancel_flag != 0) {
                            rc = -3;
                            finished = 0;
                            break;
                        }
                        DWORD to_read = avail > (DWORD)sizeof(chunk) ? (DWORD)sizeof(chunk) : avail;
                        DWORD read_now = 0;
                        if (!WinHttpReadData(hRequest, chunk, to_read, &read_now)) {
                            rc = 0;
                            finished = 0;
                            break;
                        }
                        if (read_now == 0) {
                            avail = 0;
                            break;
                        }
                        if (max_bytes > 0 && (total + (uint64_t)read_now) > max_bytes) {
                            rc = -2;
                            finished = 0;
                            break;
                        }
                        DWORD written_now = 0;
                        if (!WriteFile(hFile, chunk, read_now, &written_now, NULL) || written_now != read_now) {
                            rc = -4;
                            finished = 0;
                            break;
                        }
                        total += (uint64_t)written_now;
                        avail -= read_now;
                    }
                    if (!finished) break;
                }
                if (finished) {
                    FlushFileBuffers(hFile);
                    CloseHandle(hFile);
                    if (out_written) *out_written = total;
                    rc = 1;
                } else {
                    CloseHandle(hFile);
                    DeleteFileW((LPCWSTR)out_path_w);
                }
            }
        }
    }

    WinHttpCloseHandle(hRequest);
    WinHttpCloseHandle(hConnect);
    WinHttpCloseHandle(hSession);
    return rc;
}
#endif
