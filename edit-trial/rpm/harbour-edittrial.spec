Name:       harbour-edittrial
Summary:    Touch editing trial
Version:    0.1.0
Release:    1
License:    LGPL-2.1-or-later
URL:        https://github.com/muhnschein/office-rs
Source0:    %{name}-%{version}.tar.bz2
ExclusiveArch: aarch64
BuildRequires: pkgconfig(Qt5Core)
BuildRequires: pkgconfig(Qt5Qml)
BuildRequires: pkgconfig(Qt5Quick)
BuildRequires: pkgconfig(sailfishapp)
Requires:   sailfishsilica-qt5 >= 0.10.9
%define debug_package %{nil}
%define __provides_exclude_from ^%{_datadir}/.*$

%description
Tries editing a text document and a sheet by touch with the wordcraft and
gridcraft engines and the Sailfish keyboard. Not a product.

%prep
%setup -q -n %{name}-%{version}

%build

%install
rm -rf %{buildroot}
install -D -m 0755 prebuilt/%{name} %{buildroot}%{_bindir}/%{name}
install -d %{buildroot}%{_datadir}/%{name}
cp -r qml samples %{buildroot}%{_datadir}/%{name}/
for size in 86x86 108x108 128x128 172x172; do
    install -D -m 0644 icons/$size.png %{buildroot}%{_datadir}/icons/hicolor/$size/apps/%{name}.png
done
install -D -m 0644 %{name}.desktop %{buildroot}%{_datadir}/applications/%{name}.desktop

%files
%defattr(-,root,root,-)
%{_bindir}/%{name}
%{_datadir}/%{name}
%{_datadir}/applications/%{name}.desktop
%{_datadir}/icons/hicolor/*/apps/%{name}.png
