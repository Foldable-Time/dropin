Name:           dropin
Version:        0.2.2
Release:        1%{?dist}
Summary:        Universal installer and software manager for Linux
License:        MIT + No-Claude Clause
URL:            https://github.com/jiehua1995/dropin
Requires:       webkit2gtk4.1
Requires:       javascriptcoregtk4.1
Requires:       gtk3
Requires:       libsoup3
Requires:       glib2
Requires:       cairo
Requires:       dbus-libs
Requires:       gdk-pixbuf2
Requires:       polkit
Requires(post): desktop-file-utils
Requires(post): shared-mime-info

%description
Dropin is a local Linux package installer and a lightweight installed-software
manager. It installs .deb, .rpm, AppImage and Arch packages, and can uninstall
software from APT, Flatpak, Snap and AppImage.

%prep

%install
rm -rf %{buildroot}
mkdir -p %{buildroot}
cp -a %{_sourcedir}/payload/. %{buildroot}/
mkdir -p %{buildroot}/usr/share/doc/dropin
cp %{_sourcedir}/README.md %{_sourcedir}/LICENSE \
   %{_sourcedir}/THIRD_PARTY_NOTICES.md %{_sourcedir}/TECHNICAL.md \
   %{_sourcedir}/RELEASE_NOTES.md %{buildroot}/usr/share/doc/dropin/

%post
rm -f /usr/share/applications/dropin-manager.desktop
update-desktop-database -q /usr/share/applications || :
update-mime-database /usr/share/mime || :
gtk-update-icon-cache -q -t -f /usr/share/icons/hicolor || :

%postun
update-desktop-database -q /usr/share/applications || :
update-mime-database /usr/share/mime || :
gtk-update-icon-cache -q -t -f /usr/share/icons/hicolor || :

%files
%attr(0755,root,root) /usr/bin/dropin
%attr(0755,root,root) /usr/lib/dropin/dropin-helper
%attr(0644,root,root) /usr/share/applications/dropin.desktop
%attr(0644,root,root) /usr/share/icons/hicolor/512x512/apps/io.github.dropin.dropin.png
%attr(0644,root,root) /usr/share/mime/packages/dropin.xml
%attr(0644,root,root) /usr/share/polkit-1/actions/io.github.dropin.policy
%dir /usr/share/doc/dropin
%attr(0644,root,root) /usr/share/doc/dropin/README.md
%attr(0644,root,root) /usr/share/doc/dropin/LICENSE
%attr(0644,root,root) /usr/share/doc/dropin/THIRD_PARTY_NOTICES.md
%attr(0644,root,root) /usr/share/doc/dropin/TECHNICAL.md
%attr(0644,root,root) /usr/share/doc/dropin/RELEASE_NOTES.md

%changelog
* Sat Dec 12 2026 Jiehua <fdjiehua@gmail.com> - 0.2.2-1
- Add support for installing tar.xz, tar.gz, tar.zst, tar.bz2 and tar application archives

* Sat Dec 12 2026 Jiehua <fdjiehua@gmail.com> - 0.2.1-1
- Merge the installer and manager into a single Dropin launcher

* Sat Dec 12 2026 Jiehua <fdjiehua@gmail.com> - 0.2.0-1
- Add self-update checking and installation
- Add update management for APT, Flatpak, and Snap
- Add batch uninstall, cleanup center, and running-app warnings

* Sat Dec 12 2026 Jiehua <fdjiehua@gmail.com> - 0.1.0-1
- Initial release
