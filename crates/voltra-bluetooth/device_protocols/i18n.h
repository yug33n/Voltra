#pragma once
#include <initializer_list>
#include <string>
#include <utility>
#include <vector>
namespace i18n {
struct Language {
    std::wstring code;
    std::wstring name;
};
void Init();
std::vector<Language> Available();
std::wstring Choice();
void SetChoice(const std::wstring& code);
bool Rtl();
void OpenUserFolder();
}
const wchar_t* T(const wchar_t* en);
std::wstring T(const std::wstring& en);
std::wstring TF(const wchar_t* en, std::initializer_list<std::pair<const wchar_t*, std::wstring>> args);
