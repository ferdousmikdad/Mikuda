-- How the window of the disk image looks. Its folder is the argument.
on run argv
	set place to POSIX file (item 1 of argv) as alias
	with timeout of 30 seconds
		tell application "Finder"
			open place
			set shown to container window of place
			set current view of shown to icon view
			set toolbar visible of shown to false
			set statusbar visible of shown to false
			set bounds of shown to {200, 160, 840, 608}
			set looks to icon view options of shown
			set arrangement of looks to not arranged
			set icon size of looks to 112
			set text size of looks to 13
			set background picture of looks to file ".background:disk.png" of place
			set position of item "Mikuda.app" of place to {160, 220}
			set position of item "Applications" of place to {480, 220}
			update place without registering applications
			delay 1
			close shown
		end tell
	end timeout
end run
