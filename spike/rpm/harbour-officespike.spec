Name:       harbour-officespike
Summary:    Office engine feasibility test
Version:    0.1.0
Release:    1
License:    MIT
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
Renders a docx, an xlsx and a pptx with the wordcraft, gridcraft and
deckcraft engines, to see how they do on a phone.

%prep
%setup -q -n %{name}-%{version}

%build

%install
rm -rf %{buildroot}
install -D -m 0755 prebuilt/harbour-officespike %{buildroot}%{_bindir}/%{name}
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
