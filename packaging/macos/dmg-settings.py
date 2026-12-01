"""Finder layout for the read-only Echo installer, in logical points."""

format = "UDZO"
files = [defines["app"]]
symlinks = {"Applications": "/Applications"}
background = "packaging/macos/installer-background.tiff"
default_view = "icon-view"
window_rect = ((160, 120), (600, 364))
icon_size = 88
text_size = 14
icon_locations = {"Echo.app": (157, 212), "Applications": (443, 212)}
