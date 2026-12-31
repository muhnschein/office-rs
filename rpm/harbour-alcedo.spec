# SPDX-License-Identifier: LGPL-2.1-or-later

Name:       harbour-alcedo
Summary:    An office suite for Sailfish OS
Version:    0.1.0
Release:    1
License:    LGPLv2+ and OFL and ASL 2.0
URL:        https://github.com/muhnschein/office-rs
Source0:    %{name}-%{version}.tar.bz2
ExclusiveArch: aarch64

BuildRequires: pkgconfig(Qt5Core)
BuildRequires: pkgconfig(Qt5Qml)
BuildRequires: pkgconfig(Qt5Quick)
BuildRequires: pkgconfig(sailfishapp)
BuildRequires: qt5-qttools-linguist
BuildRequires: desktop-file-utils

Requires:   sailfishsilica-qt5 >= 0.10.9
Requires:   nemo-qml-plugin-dbus-qt5
Requires:   qt5-qtsvg-plugin-imageformat-svg
Requires:   qml(Nemo.KeepAlive)

%define debug_package %{nil}
%define use_source_date_epoch_as_buildtime 1
%define clamp_mtime_to_source_date_epoch 1
%define _buildhost alcedo-build
%define __provides_exclude_from ^%{_datadir}/.*$

%description
Alcedo opens text documents, spreadsheets and presentations. This early
version shows them and copies from them, and changes text documents and
spreadsheets.

%prep
%setup -q -n %{name}-%{version}

%build
test -x prebuilt/%{name} || { echo "prebuilt/%{name} missing: run tools/ci/cross-build.sh" >&2; exit 1; }
lrelease -idbased translations/*.ts

%install
rm -rf %{buildroot}
install -D -m 0755 prebuilt/%{name} %{buildroot}%{_bindir}/%{name}
install -d %{buildroot}%{_datadir}/%{name}/translations
cp -r qml %{buildroot}%{_datadir}/%{name}/
install -m 0644 translations/*.qm %{buildroot}%{_datadir}/%{name}/translations/
install -d %{buildroot}%{_datadir}/%{name}/fonts
cp -r third_party/fonts/caladea third_party/fonts/carlito %{buildroot}%{_datadir}/%{name}/fonts/
install -m 0644 LICENSE %{buildroot}%{_datadir}/%{name}/LICENSE
install -d %{buildroot}%{_datadir}/%{name}/licenses
install -m 0644 prebuilt/licenses/* %{buildroot}%{_datadir}/%{name}/licenses/
for size in 86x86 108x108 128x128 172x172; do
    install -D -m 0644 icons/$size/%{name}.png %{buildroot}%{_datadir}/icons/hicolor/$size/apps/%{name}.png
done
install -D -m 0644 %{name}.desktop %{buildroot}%{_datadir}/applications/%{name}.desktop
desktop-file-validate %{buildroot}%{_datadir}/applications/%{name}.desktop

%files
%defattr(-,root,root,-)
%{_bindir}/%{name}
%{_datadir}/%{name}
%{_datadir}/applications/%{name}.desktop
%{_datadir}/icons/hicolor/*/apps/%{name}.png
